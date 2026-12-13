    use super::*;

    #[test]
    fn state_distinguishes_expanded_collapsed_omitted_and_live_off() {
        let src = r#"
component App
  view
    view
      text "Open" aria-expanded=true
      text "Closed" aria-expanded=false
      text "Plain"
      text "Muted" aria-live="off"
"#;
        let plan = Plan::decode(&contract::compile(src).unwrap().encode()).unwrap();
        let session = crate::boot(&plan, 1, Default::default()).unwrap();
        let reader = session.reader();
        let state_of = |label: &str| {
            for i in 0..reader.len() {
                if let Some(node) = reader.node_at(i) {
                    if node.text == label {
                        return state(&node.properties).0;
                    }
                }
            }
            panic!("missing node {label}");
        };
        let bit = |prop_name: &str, word: &str| {
            let prop_id = catalog::PROPS
                .iter()
                .find(|row| row.1 == prop_name)
                .expect("prop ordinal")
                .0;
            catalog::STATES
                .iter()
                .find(|row| row.0 == prop_id && row.2 == word)
                .expect("state bit")
                .1
        };
        let expanded = bit("accessibilityExpanded", "");
        let collapsed = bit("accessibilityExpanded", "false");
        let live_off = bit("accessibilityLive", "off");
        let live_polite = bit("accessibilityLive", "polite");
        let live_assertive = bit("accessibilityLive", "assertive");

        assert_eq!(state_of("Open") & (expanded | collapsed), expanded);
        assert_eq!(state_of("Closed") & (expanded | collapsed), collapsed);
        assert_eq!(state_of("Plain") & (expanded | collapsed), 0);
        assert_eq!(
            state_of("Muted") & (live_off | live_polite | live_assertive),
            live_off
        );
    }
