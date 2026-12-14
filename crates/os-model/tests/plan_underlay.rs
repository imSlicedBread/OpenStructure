use os_model::{Building, Level, Model, PlanUnderlay, View, ViewParams};

#[test]
fn plan_underlay_uses_one_building_a_stable_upper_datum_and_explicit_unbounded_top() {
    let mut m = Model::new("Coordination");
    let base = *m.levels.keys().next().unwrap();
    let mut level = m.levels[&base].parameters.clone();
    let other = Building::new(
        "core.building",
        m.buildings[&level.building].parameters.clone(),
    );
    let remote = other.id();
    m.buildings.insert(remote, other);
    let building = level.building;
    let mut add = |name: &str, elevation: f64, building| {
        level.name = name.into();
        level.elevation = elevation;
        level.building = building;
        let item = Level::new("core.level", level.clone());
        let id = item.id();
        m.levels.insert(id, item);
        id
    };
    let foreign = add("Annex", 1., remote);
    let mezz = add("Stage", 2., building);
    let roof = add("Above", 4., building);
    let mut u = PlanUnderlay::at_level(&m, base).unwrap();
    assert_eq!(u.top, Some(mezz));
    assert_eq!(PlanUnderlay::at_level(&m, roof).unwrap().top, None);
    assert_eq!(u.limits(&m, roof).unwrap(), (0., Some(2.)));
    assert!(u.limits(&m, foreign).is_err());
    u.top = Some(roof);
    let mut p = ViewParams::reflected_ceiling_plan("Coordination", mezz);
    p.plan.as_mut().unwrap().underlay = Some(u);
    let view = View::new("core.view", p);
    let id = view.id();
    m.views.insert(id, view);
    m.validate().unwrap();
    for top in [base, foreign, os_core::Id::new()] {
        let mut bad = m.clone();
        bad.views
            .get_mut(&id)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .underlay
            .as_mut()
            .unwrap()
            .top = Some(top);
        assert!(bad.validate().is_err());
    }
    m.levels.get_mut(&roof).unwrap().parameters.elevation = 0.;
    assert!(m.validate().is_err());
    m.levels.get_mut(&roof).unwrap().parameters.elevation = 5.;
    assert_eq!(u.limits(&m, mezz).unwrap(), (0., Some(5.)));
    m.validate().unwrap();
}
