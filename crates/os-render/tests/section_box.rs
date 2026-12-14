use os_core::{Id, Point2};
use os_geometry::{Mesh, Profile, Solid, SurfaceIdentity, Transform, Vec3};
use os_render::{Camera, RasterFrame, RasterStyle, Scene, SectionBox, SectionScene, project_scene};
use std::f64::consts::{FRAC_PI_2, PI};

fn prism(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64) -> Solid {
    Solid {
        profile: Profile {
            vertices: [(0., 0.), (w, 0.), (w, d), (0., d)]
                .map(|(x, y)| Point2::new(x, y))
                .into(),
        },
        height: h,
        transform: Transform {
            translation: Vec3::new(x, y, z),
            rotation_z: 0.,
        },
    }
}
fn cube() -> Mesh {
    Mesh::from_prisms(&[prism(-3., -3., -3., 6., 6., 6.)]).unwrap()
}
fn camera(yaw: f64, pitch: f64) -> Camera {
    Camera {
        yaw,
        pitch,
        target: Vec3::default(),
        pixels_per_metre: 40.,
    }
}
fn render(scene: &SectionScene, camera: &Camera) -> RasterFrame {
    let triangles = scene.project(camera, 200., 200.);
    RasterFrame::render(&triangles, [200., 200.], 1., None, RasterStyle::default()).unwrap()
}
#[test]
fn six_interior_faces_are_closed_pickable_and_at_true_depth() {
    let entity = Id::new();
    let scene = Scene::from([(entity, cube())]);
    let before = scene.clone();
    for yaw in [0., 0.417] {
        let bounds = SectionBox::new(Vec3::default(), [2., 1., 3.], yaw).unwrap();
        let section = SectionScene::clip(bounds, &scene).unwrap();
        assert_eq!(section.open_surfaces(), 0);
        for (angle, pitch, depth) in [
            (0., 0., 0.5),
            (PI, 0., 0.5),
            (FRAC_PI_2, 0., 1.),
            (-FRAC_PI_2, 0., 1.),
            (0., FRAC_PI_2, 1.5),
            (0., -FRAC_PI_2, 1.5),
        ] {
            let frame = render(&section, &camera(angle + yaw, pitch));
            assert_eq!(frame.pick(100., 100.), Some(entity));
            assert!((frame.depth_at(100, 100).unwrap() - depth).abs() < 1e-6);
            assert_eq!(frame.pick(15., 100.), None);
        }
    }
    assert_eq!(scene, before);
}
#[test]
fn sliced_cells_preserve_voids_shared_faces_and_depth_of_next_element() {
    let [wall, back, front] = [Id::new(), Id::new(), Id::new()];
    let mesh = Mesh::from_prisms(&[
        prism(-2., -0.2, -2., 1.5, 0.4, 4.),
        prism(0.5, -0.2, -2., 1.5, 0.4, 4.),
        prism(-0.5, -0.2, 1., 1., 0.4, 1.),
        prism(-0.5, -0.2, -2., 1., 0.4, 1.),
    ])
    .unwrap();
    let scene = Scene::from([
        (wall, mesh),
        (
            back,
            Mesh::from_prisms(&[prism(-1., -1., -1., 2., 0.1, 2.)]).unwrap(),
        ),
        (
            front,
            Mesh::from_prisms(&[prism(-2., 1., -2., 4., 0.1, 4.)]).unwrap(),
        ),
    ]);
    let b = SectionBox::new(Vec3::new(0., -0.65, 0.), [3., 1.3, 3.], 0.).unwrap();
    let cut = SectionScene::clip(b, &scene).unwrap();
    let frame = render(&cut, &camera(0., 0.));
    assert_eq!(frame.pick(100., 100.), Some(back));
    assert!((frame.depth_at(100, 100).unwrap() + 0.9).abs() < 1e-8);
    assert_eq!(frame.pick(70., 100.), Some(wall));
    assert!(frame.depth_at(70, 100).unwrap().abs() < 1e-8);
    for x in 40..160 {
        assert_eq!(frame.pick(x as f32, 52.), Some(wall));
    }
    assert_eq!(frame.pick(32., 100.), None);
    assert_eq!(frame.pick(100., 150.), Some(wall));
    assert!(
        cut.project(&camera(0., 0.), 200., 200.)
            .iter()
            .all(|t| t.entity != front)
    );
}
#[test]
fn vertical_and_horizontal_clips_keep_material_and_open_surfaces_have_no_fake_cap() {
    let (id, material) = (Id::new(), Id::new());
    let mut mesh = cube();
    mesh.surfaces = vec![
        SurfaceIdentity {
            material: Some(material),
            layer: None
        };
        mesh.triangles.len()
    ];
    let scene = Scene::from([(id, mesh)]);
    let all = SectionBox::around(scene.values(), 0., 0.).unwrap();
    let cam = camera(0., 0.);
    assert_eq!(
        SectionScene::clip(all, &scene)
            .unwrap()
            .project(&cam, 200., 200.),
        project_scene(&scene, &cam, 200., 200.)
    );
    let cut = all.offset(0, -3.).unwrap().offset(5, -3.).unwrap();
    let clipped = SectionScene::clip(cut, &scene).unwrap();
    assert!(
        clipped
            .project(&cam, 200., 200.)
            .iter()
            .any(|t| t.surface.material == Some(material))
    );
    let frame = render(&clipped, &cam);
    assert_eq!(frame.pick(120., 120.), Some(id));
    assert_eq!(frame.pick(80., 120.), None);
    assert_eq!(frame.pick(120., 80.), None);
    let mut open = scene;
    open.get_mut(&id).unwrap().triangles.truncate(10);
    let clipped = SectionScene::clip(cut, &open).unwrap();
    assert_eq!(clipped.open_surfaces(), 1);
    assert_eq!(
        render(&clipped, &camera(0., FRAC_PI_2)).pick(120., 120.),
        None
    );
}

#[test]
fn rotated_box_offsets_keep_opposite_plane_and_large_site_fit_stable() {
    let mut mesh = cube();
    for p in &mut mesh.vertices {
        p.x += 932000.;
        p.y -= 500000.;
    }
    let b = SectionBox::around([&mesh], 0.23, 0.1).unwrap();
    for face in 0..6 {
        let moved = b.offset(face, 0.123).unwrap();
        assert!((moved.size()[face / 2] - b.size()[face / 2] - 0.123).abs() < 1e-8);
        for (index, (p, q)) in b.corners().into_iter().zip(moved.corners()).enumerate() {
            let d = (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z);
            let expected = if (index >> (face / 2)) & 1 == face & 1 {
                0.123
            } else {
                0.
            };
            assert!((d - expected).abs() < 1e-8);
        }
    }
    let mut c = camera(-0.4, 0.4);
    b.fit(&mut c, 390., 300.);
    for p in b.corners() {
        let q = c.project(p, 390., 300.);
        assert!((33.9..=356.1).contains(&q.x) && (33.9..=266.1).contains(&q.y));
    }
    assert!(b.offset(6, 0.).is_err());
    assert!(b.offset(0, -b.size()[0]).is_err());
    assert!(b.offset(1, f64::NAN).is_err());
    assert!(SectionBox::around([], 0., 0.).is_err());
    assert!(SectionBox::new(Vec3::default(), [1., 0., 1.], 0.).is_err());
}

#[test]
fn tangent_cell_of_a_disconnected_mesh_leaves_no_ghost_face() {
    let id = Id::new();
    let cells = Mesh::from_prisms(&[
        prism(-0.5, 0., -1., 1., 0.5, 2.),
        prism(1., -0.8, -1., 0.5, 0.4, 2.),
    ])
    .unwrap();
    let scene = Scene::from([(id, cells)]);
    let bounds = SectionBox::new(Vec3::new(0., -0.5, 0.), [4., 1., 3.], 0.).unwrap();
    let clipped = SectionScene::clip(bounds, &scene).unwrap();
    for yaw in [0., PI] {
        let frame = render(&clipped, &camera(yaw, 0.));
        assert_eq!(frame.pick(100., 100.), None);
        assert_eq!(
            frame.pick(if yaw == 0. { 150. } else { 50. }, 100.),
            Some(id)
        );
    }
}

#[test]
fn oblique_section_caps_match_solid_intersections_across_the_full_image() {
    let id = Id::new();
    let scene = Scene::from([(id, cube())]);
    let b = SectionBox::new(Vec3::new(2.6, 2.2, 1.), [2., 2.8, 1.7], 0.61).unwrap();
    let clipped = SectionScene::clip(b, &scene).unwrap();
    let view = Camera {
        target: b.center(),
        ..camera(0., FRAC_PI_2)
    };
    let image = render(&clipped, &view);
    let (s, c) = b.yaw().sin_cos();
    for j in 0..200 {
        for i in 0..200 {
            let x = (i as f64 + 0.5 - 100.) / 40.;
            let y = (j as f64 + 0.5 - 100.) / 40.;
            let expected =
                (x * c + y * s).abs() <= 1. && (y * c - x * s).abs() <= 1.4 && x <= 0.4 && y <= 0.8;
            let d = image.depth_at(i, j);
            assert_eq!(d.is_some(), expected, "pixel {i},{j}");
            if let Some(z) = d {
                assert!((z - 0.85).abs() < 1e-6);
            }
        }
    }
}
