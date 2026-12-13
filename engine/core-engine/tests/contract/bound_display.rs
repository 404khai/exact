use super::{host, received, Engine, Event, Snapshot, Text, Verdict, VIEWPORT};

#[test]
fn display_slot_toggle_reflows_the_sibling_on_each_press() {
    let plan = contract::compile(include_str!(
        "../../../core-plan/tests/fixtures/display-toggle.contract"
    ))
    .unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y, label: &str| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let button = root.children[1];
        assert_eq!(scene.item(button).unwrap().node.y, y);
        assert_eq!(scene.row::<Text>(root.children[2]).unwrap().1, label);
        button
    };
    let node = check(&mut engine, 24., "flex");
    for (y, label) in [(0., "none"), (24., "flex")] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y, label), node);
    }
}

#[test]
fn bound_block_display_restores_stacked_children_and_reflows_the_next_box() {
    let plan = contract::compile(
        r#"component App:
  state removed = false
  action toggle:
    removed = !removed
  view:
    view:
      view display=(removed ? "none" : "block"):
        view height=12
        text "Panel" height=16
      button "Toggle" press=toggle
"#,
    )
    .unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, height| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let panel = scene.item(root.children[0]).unwrap();
        let button = root.children[1];
        assert_eq!(panel.node.height, height);
        assert_eq!(scene.item(button).unwrap().node.y, height);
        if height > 0. {
            assert_eq!(scene.item(panel.children[1]).unwrap().node.y, 12.);
        }
        button
    };
    let node = check(&mut engine, 28.);
    for height in [0., 28.] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, height), node);
    }
}
