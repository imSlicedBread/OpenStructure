use os_core::Id;
use os_geometry::{Mesh, Vec3};
use os_render::{Camera, RasterFrame, RasterStyle, Scene, project_meshes, project_scene};

fn panel(x: f64, z: f64) -> Mesh {
    Mesh {
        vertices: vec![
            Vec3::new(x - 1., -1., z),
            Vec3::new(x + 1., -1., z),
            Vec3::new(x + 1., 1., z),
            Vec3::new(x - 1., 1., z),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        ..Default::default()
    }
}

#[test]
fn filtered_fit_and_depth_use_the_same_members_in_mixed_layers() {
    let [front, behind, remote] = [Id::new(), Id::new(), Id::new()];
    let host = Scene::from([(front, panel(0., 4.)), (remote, panel(70., 0.))]);
    let link = Scene::from([(behind, panel(0., 2.))]);
    let mut camera = Camera {
        yaw: 0.,
        pitch: std::f64::consts::FRAC_PI_2,
        ..Default::default()
    };
    let selected = || {
        host.iter()
            .filter(|(id, _)| **id == front)
            .chain(link.iter())
    };
    camera.fit_meshes(selected().map(|(_, mesh)| mesh), 160., 120.);
    assert_eq!(camera.target, Vec3::new(0., 0., 3.));
    let before = camera;
    camera.fit_meshes(std::iter::empty(), 160., 120.);
    assert_eq!(camera, before);
    let full = project_meshes(selected(), &camera, 160., 120.);
    assert_eq!(full.len(), 4);
    let hidden = project_meshes(
        selected().filter(|(id, _)| **id != front),
        &camera,
        160.,
        120.,
    );
    assert_eq!(hidden, project_scene(&link, &camera, 160., 120.));
    for scale in [1., 1.5] {
        for (triangles, expected) in [(&full, front), (&hidden, behind)] {
            let frame =
                RasterFrame::render(triangles, [160., 120.], scale, None, RasterStyle::default())
                    .unwrap();
            assert_eq!(frame.pick(80., 60.), Some(expected));
        }
    }
}

#[test]
fn display_edges_follow_depth_steps_without_coplanar_seams_or_new_pick_owners() {
    let id = Id::new();
    let camera = Camera {
        yaw: 0.,
        pitch: std::f64::consts::FRAC_PI_2,
        target: Vec3::default(),
        pixels_per_metre: 20.,
    };
    let triangles = project_scene(&Scene::from([(id, panel(0., 0.))]), &camera, 80., 80.);
    let mut frame =
        RasterFrame::render(&triangles, [80., 80.], 1., None, RasterStyle::default()).unwrap();
    let before = frame.rgba.clone();
    frame.shade_visible_edges(20.);
    assert_eq!(frame.rgba[40 * 80 + 40], before[40 * 80 + 40]);
    assert_ne!(frame.rgba[20 * 80 + 40], before[20 * 80 + 40]);
    assert_eq!(frame.rgba[19 * 80 + 40], [0; 4]);
    let mut stepped = triangles.clone();
    let mut front = triangles;
    for t in &mut front {
        for p in &mut t.points {
            p.x += 20.;
            p.depth += 0.1;
        }
    }
    stepped.extend(front);
    let mut frame =
        RasterFrame::render(&stepped, [80., 80.], 1., None, RasterStyle::default()).unwrap();
    let before = frame.rgba.clone();
    let depth = frame.depth_at(40, 40);
    frame.shade_visible_edges(20.);
    assert_ne!(frame.rgba[40 * 80 + 40], before[40 * 80 + 40]);
    assert_eq!(frame.rgba[40 * 80 + 41], before[40 * 80 + 41]);
    assert_eq!(frame.pick(40., 40.), Some(id));
    assert_eq!(frame.depth_at(40, 40), depth);
}

#[test]
fn multi_selection_keeps_distinct_owners_and_unselected_color() {
    let [a, b, c] = [Id::new(), Id::new(), Id::new()];
    let scene = Scene::from([(a, panel(-3., 0.)), (b, panel(0., 0.)), (c, panel(3., 0.))]);
    let camera = Camera {
        yaw: 0.,
        pitch: std::f64::consts::FRAC_PI_2,
        target: Vec3::default(),
        pixels_per_metre: 10.,
    };
    let triangles = project_scene(&scene, &camera, 100., 50.);
    let style = RasterStyle::default();
    let original = RasterFrame::render(&triangles, [100., 50.], 1., None, style).unwrap();
    let selected = RasterFrame::render_with_selection(
        &triangles,
        [100., 50.],
        1.,
        |id| [a, c].contains(&id),
        style,
        &Default::default(),
    )
    .unwrap();
    for (id, x) in [(a, 20), (b, 50), (c, 80)] {
        let i = 25 * selected.width + x;
        assert_eq!(selected.pick(x as f32, 25.), Some(id));
        assert_eq!(selected.depth_at(x, 25), original.depth_at(x, 25));
        assert_eq!(selected.rgba[i] == original.rgba[i], id == b);
    }
}
