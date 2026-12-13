use super::{host, received, Engine, Event, Snapshot, Verdict, VIEWPORT};

#[test]
fn display_prefix_suffix_distinguishes_both_ends_of_the_same_string() {
    check_display_swap(
        include_str!("../../../core-plan/tests/fixtures/display-prefix-suffix.contract"),
        36.,
    );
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
        36.,
    );
}

fn check_display_swap(source: &str, alternate_y: f32) {
    let plan = contract::compile(source).unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let button = *root.children.last().unwrap();
        assert_eq!(scene.item(button).unwrap().node.y, y);
        (root.children[0], button)
    };
    let (panel, node) = check(&mut engine, 24.);
    for y in [alternate_y, 24.] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y), (panel, node));
    }
}

#[test]
fn display_length_guard_reflows_siblings_when_a_list_empties_and_refills() {
    check_display_swap(
        r#"component App:
  state items = [1]
  action toggle:
    items = (items.length == 0 ? [1] : [])
  view:
    column:
      view height=24 display=(items.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        0.,
    );
}

#[test]
fn display_length_guard_reflows_siblings_when_a_query_clears_and_refills() {
    check_display_swap(
        r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      view height=24 display=(query.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        0.,
    );
}

#[test]
fn display_length_guard_reflows_a_retained_row_when_its_item_changes() {
    check_display_swap(
        r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      for name, i in [query] key=i:
        view height=24 display=(name.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        0.,
    );
}

#[test]
fn display_length_guard_needs_the_dynamic_guard_link() {
    let source = r#"component App:
  state query = "a"
  state shown = true
  view:
    view display=(query.length > 0 ? "flex" : "none")
"#;
    let masked = |source: &str| {
        let plan = contract::compile(source).unwrap();
        exact_core_engine::CoreEngine::new_with_mask(
            &plan,
            1,
            host(VIEWPORT),
            !exact_core_plan::GUARD_CALLS,
        )
    };
    masked(&source.replace("query.length > 0", "shown")).unwrap();
    let error = masked(source)
        .err()
        .expect("a length guard needs GUARD_CALLS");
    assert!(error.contains("style-binding.computed"), "{error}");
}
