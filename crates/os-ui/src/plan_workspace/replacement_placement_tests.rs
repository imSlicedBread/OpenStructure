use super::*;

#[test]
fn same_station_door_replaced_by_window_has_phase_specific_cutouts_and_one_undo() {
    use os_model::{ElementLifecycle, PhaseFilter};

    for (size, scale) in PROFILES {
        let (mut h, prior) = Harness::movable(OpeningKind::Door, false, false, size, scale);
        let model = h.app.editor.document.model();
        let existing = model.existing_phase().unwrap();
        let demolition = model.latest_phase().unwrap();
        let renovation = os_model::new_phase("Replacement work", 2);
        let target = renovation.id();
        let mut view = model.views[&h.view].parameters.clone();
        let plan = view.plan.as_mut().unwrap();
        plan.target_phase = Some(target);
        plan.phase_filter = PhaseFilter::ShowAll;
        h.app
            .editor
            .commands(
                "Prepare replacement plan",
                vec![
                    Command::AddPhase(renovation),
                    Command::SetElementLifecycle {
                        element: h.wall,
                        lifecycle: ElementLifecycle {
                            created_in: existing,
                            demolished_in: None,
                        },
                    },
                    Command::SetElementLifecycle {
                        element: prior,
                        lifecycle: ElementLifecycle {
                            created_in: existing,
                            demolished_in: Some(demolition),
                        },
                    },
                    Command::UpdateView {
                        id: h.view,
                        parameters: view,
                    },
                ],
            )
            .unwrap();
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let old = &before.openings[&prior].parameters;
        h.begin(OpeningKind::Window);
        h.text_click("Exact position");
        enter_clearance(&mut h, &old.offset.to_string());
        // Acquire the host away from the cut. Exact position fixes the opening station.
        let pointer = h.width_point(5.5);
        h.hover(pointer);
        let candidate = preview(&h, pointer).unwrap().unwrap();
        assert!(candidate.message.is_none(), "{:?}", candidate.message);
        assert_eq!(candidate.parameters.offset, old.offset);
        h.click(pointer);
        h.settle();
        let after = h.app.editor.document.model().clone();
        let replacement = h.app.selected.unwrap();
        assert_ne!(replacement, prior);
        assert_eq!(after.openings.len(), before.openings.len() + 1);
        assert_eq!(after.openings[&prior], before.openings[&prior]);
        assert_eq!(
            after.element_lifecycles[&prior],
            before.element_lifecycles[&prior]
        );
        let new = &after.openings[&replacement].parameters;
        assert_eq!((new.host, new.offset), (old.host, old.offset));
        let committed = h.app.editor.document.history_stats();
        assert_eq!(committed.undo_entries, history.undo_entries + 1);

        for (phase, id, absent, kind) in [
            (existing, prior, replacement, OpeningKind::Door),
            (target, replacement, prior, OpeningKind::Window),
        ] {
            let (members, diagnostics) = crate::viewport::physical_wall_membership(&after, phase);
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            assert!(members.contains(&id));
            assert!(!members.contains(&absent));
            let wall = os_geometry::walls::NativeWall::from_model_scoped(&after, h.wall, &members)
                .unwrap();
            let cut = after
                .resolve_opening(&after.openings[&id].parameters)
                .unwrap();
            assert_eq!(cut.kind, kind);
            assert_eq!(wall.openings.as_slice(), std::slice::from_ref(&cut));
            let host = &after.walls[&h.wall].parameters;
            let volume = (host.length() * host.height - cut.width * cut.height) * host.thickness;
            assert!((wall.mesh().unwrap().signed_volume() - volume).abs() < 1e-8);
        }

        h.hover(pointer);
        let duplicate = preview(&h, pointer).unwrap().unwrap();
        assert_eq!(duplicate.parameters.offset, old.offset);
        assert!(
            duplicate
                .message
                .as_deref()
                .is_some_and(|message| message.contains("separation")),
            "{:?}",
            duplicate.message
        );
        h.click(pointer);
        assert!(h.app.status_error);
        assert_eq!(h.app.editor.document.model(), &after);
        assert_eq!(h.app.editor.document.history_stats(), committed);
        h.frame(vec![escape()]);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("replacement.osb");
        h.app.editor.save(&path).unwrap();
        let mut reopened = Editor::new().unwrap();
        reopened.open(&path).unwrap();
        assert_eq!(reopened.document.model(), &after);
        assert!(!reopened.scene.contains_key(&h.wall));
        assert!(reopened.scene.contains_key(&prior));
        assert!(reopened.scene.contains_key(&replacement));
    }
}
