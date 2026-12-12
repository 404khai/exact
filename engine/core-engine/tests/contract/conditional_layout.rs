use super::{host, received, Engine, Event, Snapshot, Text, Verdict, VIEWPORT};

#[test]
fn optional_display_reflows_the_panel_on_show_and_hide() {
    let plan = contract::compile(include_str!(
        "../../../core-plan/tests/fixtures/optional-display.contract"
    ))
    .unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y, label: &str| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        assert_eq!(scene.item(root.children[1]).unwrap().node.y, y);
        assert_eq!(scene.row::<Text>(root.children[3]).unwrap().1, label);
        [root.children[1], root.children[2]]
    };
    let buttons = check(&mut engine, 0., "hidden");
    for (node, y, label) in [(buttons[0], 24., "shown"), (buttons[1], 0., "hidden")] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y, label), buttons);
    }
}

#[test]
fn conditional_description_margins_match_static_layout_after_remount() {
    for (direction, font, list, description, top, bottom, left, right) in [
        ("ltr", 16, "", "", 16., 16., 40., 0.),
        ("rtl", 20, "", "", 20., 20., 0., 40.),
        (
            "rtl",
            16,
            " margin-top=4 margin-bottom=6",
            " margin-left=12 margin-right=8",
            4.,
            6.,
            12.,
            8.,
        ),
    ] {
        let fixed = format!(
            r#"dl{list}:
  dt:
    text "Day" height=16
  dd{description}:
    text "24 h" height=16"#
        );
        let indent = |body: &str| body.replace('\n', "\n  ");
        let conditional = format!("if shown:\n  {}", indent(&fixed));
        let nested = format!("for entry in [1] key=entry:\n  {}", indent(&conditional));
        for (body, turns) in [(fixed, 0), (conditional, 2), (nested, 2)] {
            let input = format!(
                r#"component App:
  state shown = true
  action toggle:
    shown = !shown
  view:
    view:
      view width=200 direction="{direction}" font-size={font}:
        view height=8
        {}
        view height=8
      button "Toggle" press=toggle
"#,
                body.replace('\n', "\n        ")
            );
            let plan = contract::compile(&input).unwrap();
            let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
            engine.open("/").unwrap();
            let mut scene = Snapshot::default();
            for turn in 0..=turns {
                let ack = received(&mut engine, &mut scene);
                assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
                let root = scene.item(scene.tables().roots[0]).unwrap();
                let container = scene.item(root.children[0]).unwrap();
                if turn == 1 {
                    assert_eq!(container.children.len(), 2);
                    assert_eq!(container.node.height, 16.);
                } else {
                    assert_eq!(container.node.height, 48. + top + bottom);
                    let dl = scene.item(container.children[1]).unwrap();
                    let dd = &scene.item(dl.children[1]).unwrap().node;
                    assert_eq!((dl.node.y, dl.node.height), (8. + top, 32.));
                    assert_eq!((dd.x, dd.width), (left, 200. - left - right));
                }
                if turn < turns {
                    let node = root.children[1];
                    assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
                    assert_eq!(engine.run(), Verdict::Accepted);
                }
            }
        }
    }
}
