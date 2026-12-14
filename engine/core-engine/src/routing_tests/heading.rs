use super::{host, Op};

#[test]
fn projected_header_keeps_the_authored_weight_and_first_subtitle() {
    let source = r#"routes nav:
  home "/"

component App:
  state phase = 0
  action advance:
    phase = phase + 1
  view:
    main navigationBack="back" width="100%" height="100%":
      column navigationKey="1" navigationBar="auto":
        header font-weight=800:
          button press=advance:
            text "Before"
          if phase < 2:
            text "Build" role="heading" aria-level=2 font-weight=(phase == 0 ? 500 : 700)
          else:
            text "Build" role="heading" aria-level=2
          button press=advance:
            text "Menu"
          text "State" role="status"
          text "Hidden" display="none"
          if phase < 2:
            column:
              text (phase == 0 ? "Running" : "Ready")
              text "Extra"
        button "Advance" testId="next" press=advance
"#;
    let plan = contract::compile(source).unwrap();
    let (mut h, _) = host(&plan);
    for (step, weight, subtitle) in [
        (0, 500, Some("Running")),
        (1, 700, Some("Ready")),
        (2, 0, None),
    ] {
        if step != 0 {
            h.apply(&Op::Press("next"));
            assert!(h.apply(&Op::Take).starts_with("taken"));
            assert!(h.apply(&Op::Present).contains("Accepted"));
        }
        let (chrome, title) = h
            .scene
            .all_reading_order()
            .into_iter()
            .find_map(|id| h.scene.row::<exact_scene::Chrome>(id))
            .expect("header");
        assert_eq!(title, "Build");
        assert_eq!(chrome.title_weight, weight);
        assert_eq!(chrome.subtitle == 0, subtitle.is_none());
        assert_eq!(
            h.scene
                .row::<exact_scene::Text>(chrome.subtitle)
                .map(|(_, value)| value.as_str()),
            subtitle
        );
    }
}
