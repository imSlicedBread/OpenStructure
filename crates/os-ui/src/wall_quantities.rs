//! Selected-wall quantities shared by the Properties footer and layer breakdown.
use super::*;
use os_geometry::walls::{LayerQuantity, NativeWall};

#[derive(PartialEq, Eq)]
struct Key {
    session: Id,
    revision: u64,
    plan_phase: Option<(Id, Id)>,
    wall: Id,
}

pub(super) struct WallQuantities {
    key: Key,
    pub(super) phase: Option<String>,
    net: Option<f64>,
    pub(super) layers: Option<Vec<LayerQuantity>>,
}

impl WallQuantities {
    fn capture(model: &Model, key: Key) -> Self {
        let target = key.plan_phase.map(|(_, phase)| phase);
        let wall = match target {
            Some(phase) => {
                let (members, diagnostics) = viewport::physical_wall_membership(model, phase);
                if diagnostics.is_empty() && members.contains(&key.wall) {
                    NativeWall::from_model_scoped(model, key.wall, &members).ok()
                } else {
                    None
                }
            }
            None => NativeWall::from_model(model, key.wall).ok(),
        };
        Self {
            key,
            phase: target
                .and_then(|id| model.phases.get(&id))
                .map(|p| p.parameters.name.clone()),
            net: wall.as_ref().and_then(|w| w.net_volume().ok()),
            layers: wall.and_then(|w| w.layer_quantities().ok()),
        }
    }

    pub(super) fn net_label(&self) -> String {
        match (self.net, &self.phase) {
            (Some(volume), Some(_)) => format!("Phase net volume: {volume:.3} m³"),
            (Some(volume), None) => format!("Model net volume: {volume:.3} m³"),
            (None, Some(phase)) => format!("Net volume unavailable in {phase}"),
            (None, None) => "Model net volume unavailable".into(),
        }
    }
}

impl DesktopApp {
    pub(super) fn selected_wall_quantities(&mut self, wall: Id) -> &WallQuantities {
        let key = Key {
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            plan_phase: self.pinned_plan_phase(),
            wall,
        };
        if self.wall_quantities.as_ref().is_none_or(|q| q.key != key) {
            self.wall_quantities = Some(WallQuantities::capture(self.editor.document.model(), key));
        }
        self.wall_quantities
            .as_ref()
            .expect("wall quantities captured")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_model::{
        LayerFunction, Material, MaterialParams, OpeningDefinition, PhaseFilter, WallAnchor,
        WallEndpoint, WallJoinParams, WallLayer, WallPath, WallType, WallTypeAssignment,
        WallTypeParams,
    };

    fn assert_quantities(app: &mut DesktopApp, wall: Id, face_area: f64) {
        let quantities = app.selected_wall_quantities(wall);
        let net = quantities.net.unwrap();
        let layers = quantities.layers.as_ref().unwrap();
        assert_eq!(layers.len(), 2);
        assert!((net - face_area * 0.2).abs() < 1e-9);
        assert!((net - layers.iter().map(|q| q.volume_m3).sum::<f64>()).abs() < 1e-9);
        let core = layers.iter().find(|q| q.name == "Core").unwrap();
        let lining = layers.iter().find(|q| q.name == "Lining").unwrap();
        assert!((core.volume_m3 - face_area * 0.15).abs() < 1e-9);
        assert!((core.mass_kg.unwrap() - face_area * 0.15 * 1500.).abs() < 1e-8);
        assert!((lining.volume_m3 - face_area * 0.05).abs() < 1e-9);
        assert_eq!(lining.mass_kg, None);
    }

    #[test]
    fn pinned_wall_quantities_follow_physical_apertures_joins_and_undo() {
        let (mut editor, view, walls, phases, openings) = viewport::split_phase_fixture();
        let wall = walls[0];
        let material = Material::new(
            "core.material",
            MaterialParams {
                name: "Masonry".into(),
                density_kg_m3: 1500.,
                color: [150; 3],
                cut_pattern: None,
            },
        );
        let ty = WallType::new(
            "core.wall_type",
            WallTypeParams {
                name: "Phased wall".into(),
                layers: vec![
                    WallLayer {
                        id: Id::new(),
                        name: "Core".into(),
                        thickness: 0.15,
                        function: LayerFunction::Structure,
                        material: Some(material.id()),
                    },
                    WallLayer {
                        id: Id::new(),
                        name: "Lining".into(),
                        thickness: 0.05,
                        function: LayerFunction::Insulation,
                        material: None,
                    },
                ],
            },
        );
        let type_id = ty.id();
        let model = editor.document.model();
        let mut smaller = model.openings[&openings[0]].parameters.clone();
        let OpeningDefinition::Legacy { width, .. } = &mut smaller.definition else {
            panic!("fixture opening should be independent")
        };
        *width = 0.6;
        let mut neighbor = model.walls[&walls[1]].parameters.clone();
        neighbor.path = WallPath::Straight {
            start: Point2::new(0., -2.),
            end: Point2::new(0., 2.),
        };
        editor
            .commands(
                "Layered joined wall",
                vec![
                    Command::AddMaterial(material),
                    Command::AddWallType(ty),
                    Command::AssignWallType {
                        wall,
                        assignment: Some(WallTypeAssignment {
                            type_id,
                            flipped: false,
                        }),
                    },
                    Command::UpdateWall {
                        id: walls[1],
                        parameters: neighbor,
                    },
                    Command::UpdateOpening {
                        id: openings[0],
                        parameters: smaller,
                    },
                ],
            )
            .unwrap();
        editor
            .join_walls(WallJoinParams::Tee {
                host: walls[1],
                station: 2.,
                branch: WallAnchor {
                    wall,
                    endpoint: WallEndpoint::Start,
                },
            })
            .unwrap();
        let mut app = DesktopApp::new().unwrap();
        app.editor = editor;
        app.plans.active = Some(view);
        app.select(Some(wall));
        // New neighbor trims 0.1 m; the new and temporary panels each cut 0.8 m².
        let renovated = 5.9 * 3. - 1.6;
        assert_quantities(&mut app, wall, renovated);
        let expected_name = app.editor.document.model().phases[&phases[1]]
            .parameters
            .name
            .clone();
        let quantity = app.selected_wall_quantities(wall);
        assert_eq!(quantity.phase.as_deref(), Some(expected_name.as_str()));
        assert_eq!(
            quantity.net_label(),
            format!("Phase net volume: {:.3} m³", renovated * 0.2)
        );
        crate::plan::phase_tests::set_phase(
            &mut app.editor,
            view,
            phases[1],
            PhaseFilter::ShowDemolished,
        );
        assert_quantities(&mut app, wall, renovated);
        crate::plan::phase_tests::set_phase(&mut app.editor, view, phases[0], PhaseFilter::ShowAll);
        assert_quantities(&mut app, wall, 6. * 3. - 0.6);
        let phase_name = app.editor.document.model().phases[&phases[0]]
            .parameters
            .name
            .clone();
        let absent = app.selected_wall_quantities(walls[1]);
        assert_eq!(absent.net, None);
        assert!(absent.layers.is_none());
        assert_eq!(
            absent.net_label(),
            format!("Net volume unavailable in {phase_name}")
        );
        app.editor.undo().unwrap();
        assert_quantities(&mut app, wall, renovated);

        let mut settings = app.editor.document.model().views[&view].parameters.clone();
        settings.plan.as_mut().unwrap().target_phase = None;
        app.editor
            .command(
                "Unpin",
                Command::UpdateView {
                    id: view,
                    parameters: settings,
                },
            )
            .unwrap();
        let full = 5.9 * 3. - 0.6 - 3. * 0.8;
        assert_quantities(&mut app, wall, full);
        assert_eq!(
            app.selected_wall_quantities(wall).net_label(),
            format!("Model net volume: {:.3} m³", full * 0.2)
        );
        assert!(app.selected_wall_quantities(wall).phase.is_none());
        app.editor.undo().unwrap();
        app.plans.active = None;
        assert_quantities(&mut app, wall, full);
        assert!(app.selected_wall_quantities(wall).phase.is_none());
    }
}
