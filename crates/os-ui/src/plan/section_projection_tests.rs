use super::*;
use os_geometry::{
    Profile, Solid, Transform, Vec3,
    elevation::{ElevationBounds, MAX_ELEVATION_TRIANGLES},
};

fn projection_volume() -> FacadeVolume {
    FacadeVolume {
        origin: Point2::new(0., 0.),
        axis: Point2::new(1., 0.),
        left_side: false,
        bounds: ElevationBounds {
            min_station: 0.,
            max_station: 8.,
            bottom_elevation: -1.,
            top_elevation: 3.,
        },
        near: 0.,
        far: 3.8,
    }
}

fn prism(x: f64, width: f64, depth: f64, z: f64, height: f64) -> Solid {
    Solid {
        profile: Profile {
            vertices: vec![
                Point2::new(0., 0.),
                Point2::new(width, 0.),
                Point2::new(width, 0.25),
                Point2::new(0., 0.25),
            ],
        },
        height,
        transform: Transform {
            translation: Vec3::new(x, depth, z),
            ..Default::default()
        },
    }
}

#[test]
fn section_projection_charges_candidate_faces_and_preserves_partial_occlusion() {
    let volume = projection_volume();
    let front_id = Id::new();
    let rear_id = Id::new();
    let material = material_surface(Some(Id::new()));
    let mut solids = vec![prism(2., 4., 1., 0., 2.)];
    // The same mesh contains a foreground solid and hundreds of solids
    // beyond the far plane, so its overall bounds overlap the view volume.
    solids.extend((0..=MAX_ELEVATION_TRIANGLES / 12).map(|i| prism(2., 4., 4. + i as f64, 0., 2.)));
    let front = Mesh::from_prisms(&solids).unwrap();
    assert!(front.triangles.len() > MAX_ELEVATION_TRIANGLES);
    let rear = Mesh::from_prisms(&[prism(-1., 8., 2., 0.5, 1.)]).unwrap();
    let mut fills = SectionFills::new(Some(volume));
    fills.record_projection(rear_id, material, &rear).unwrap();
    fills.record_projection(front_id, material, &front).unwrap();
    let lines = fills.projected().unwrap();
    let rear_lines: Vec<_> = lines.iter().filter(|line| line.entity == rear_id).collect();
    assert_eq!(lines.len(), 9);
    assert_eq!(rear_lines.len(), 5);
    assert!(lines.iter().all(|line| line.surface == material));
    for z in [0.5, 1.5] {
        for (start, end) in [(0., 2.), (6., 7.)] {
            assert!(rear_lines.iter().any(|line| {
                line.start.distance(Point2::new(start, z)) <= ELEVATION_TOLERANCE
                    && line.end.distance(Point2::new(end, z)) <= ELEVATION_TOLERANCE
            }));
        }
    }
    // Clipping the original edges leaves no synthetic edge at station zero.
    assert!(
        rear_lines
            .iter()
            .any(|line| { line.start == Point2::new(7., 0.5) && line.end == Point2::new(7., 1.5) })
    );
}

#[test]
fn section_projection_reports_excessive_candidate_faces() {
    let volume = projection_volume();
    let solids: Vec<_> = (0..=MAX_ELEVATION_TRIANGLES / 4)
        .map(|i| prism(i as f64 * 0.005, 0.002, 1., 0., 2.))
        .collect();
    let mesh = Mesh::from_prisms(&solids).unwrap();
    let mut fills = SectionFills::new(Some(volume));
    fills
        .record_projection(Id::new(), SurfaceIdentity::default(), &mesh)
        .unwrap();
    let error = fills.projected().unwrap_err();
    assert!(matches!(
        error,
        os_core::Error::Invalid(message)
            if message == "Section incomplete: projection triangle budget exceeded"
    ));
}
