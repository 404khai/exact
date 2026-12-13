use super::{host, received, Engine, Event, Snapshot, Verdict, VIEWPORT};

#[test]
fn display_prefix_suffix_distinguishes_both_ends_of_the_same_string() {
    check_display_swap(include_str!(
        "../../../core-plan/tests/fixtures/display-prefix-suffix.contract"
    ));
}

#[test]
fn display_includes_distinguishes_substrings_from_list_members() {
    check_display_swap(
        r#"component App:
  state filter = "friends"
  state tags = ["friend", "work"]
  action toggle:
    filter = (filter == "friends" ? "work" : "friends")
  view:
    column:
      view height=24 display=(filter.includes("friend") ? "flex" : "none")
      view height=36 display=(tags.includes(filter) ? "flex" : "none")
      button "Toggle" press=toggle
"#,
    );
}

fn check_display_swap(source: &str) {
    let plan = contract::compile(source).unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let button = root.children[2];
        assert_eq!(scene.item(button).unwrap().node.y, y);
        button
    };
    let node = check(&mut engine, 24.);
    for y in [36., 24.] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y), node);
    }
}

#[test]
fn display_length_guard_reflows_siblings_when_a_list_empties_and_refills() {
    let plan = contract::compile(
        r#"component App:
  state items = [1]
  action toggle:
    items = (items.length == 0 ? [1] : [])
  view:
    column:
      view height=24 display=(items.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
    )
    .unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let check = |engine: &mut exact_core_engine::CoreEngine, scene: &mut Snapshot, y| {
        let ack = received(engine, scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.tables().roots[0];
        let button = scene.item(root).unwrap().children[1];
        assert_eq!(scene.item(button).unwrap().node.y, y);
        button
    };
    let button = check(&mut engine, &mut scene, 24.);
    for y in [0., 24.] {
        assert_eq!(engine.post(Event::Press { node: button }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, &mut scene, y), button);
    }
}
