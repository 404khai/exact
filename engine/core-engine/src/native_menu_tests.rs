#[test]
fn bar_menu_projects_checked_rows_and_routes_the_selected_press() {
    use crate::failure_tests::{Host, Op};
    let plan=contract::compile(r#"routes nav:
  home "/"
  detail "/detail"
component App:
  state checked = false
  action toggle:
    checked = !checked
  action next:
    nav = push(nav, "/detail")
  view:
    main:
      for e in stack(nav) key=e.id:
        column navigationKey=`${e.id}`:
          header:
            h2 "Page"
            row role="group":
              button popovertarget="choices" testId="open":
                text "Collections"
          column id="choices" popover="auto" role="menu" testId="menu":
            for i in ["Lake", "City"] key=i:
              button role="menuitemcheckbox" aria-checked=checked press=toggle popovertarget="choices" popovertargetaction="hide" testId=i:
                text i
          button press=next testId="next":
            text "Next"
"#).unwrap();
    let mut h = Host::new(&plan);
    let opened = h.apply(&Op::Open("/"));
    let taken = h.apply(&Op::Present);
    assert!(taken.starts_with("taken"), "{opened}, {taken}");
    let button = h.node("open");
    let menu = h.node("menu");
    let lake = h.node("Lake");
    for checked in [false, true] {
        assert!(h.scene.row::<exact_scene::ChromeItem>(button).is_some());
        assert!(h.scene.accepts_target(&exact_scene::Target::new(
            h.scene.header.revision,
            button,
            h.scene.item(button).unwrap().node.generation
        )));
        assert_eq!(
            h.scene
                .row::<exact_scene::Invocation>(button)
                .unwrap()
                .0
                .target,
            menu
        );
        assert_eq!(
            h.scene
                .row::<exact_scene::DialogPart>(lake)
                .unwrap()
                .0
                .owner,
            menu
        );
        assert_eq!(
            h.scene.row::<exact_scene::Authored>(lake).unwrap().0.state
                & exact_scene::state::CHECKED
                != 0,
            checked
        );
        assert!(h.scene.accepts_target(&exact_scene::Target::new(
            h.scene.header.revision,
            lake,
            h.scene.item(lake).unwrap().node.generation
        )));
        h.apply(&Op::Press("Lake"));
        assert!(h.apply(&Op::Present).starts_with("taken"));
    }

    h.apply(&Op::Press("next"));
    assert!(h.apply(&Op::Present).starts_with("taken"));
    let pairs: Vec<_> = h
        .scene
        .all_reading_order()
        .into_iter()
        .filter_map(|id| {
            let bar = h.scene.row::<exact_scene::ChromeItem>(id)?.0;
            let target = h.scene.row::<exact_scene::Invocation>(id)?.0.target;
            assert_eq!(h.scene.parent(target), Some(bar.route));
            Some((bar.route, target))
        })
        .collect();
    assert_eq!(pairs.len(), 2);
    assert_ne!(pairs[0].1, pairs[1].1);
}
