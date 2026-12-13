use super::{admit, compile};

#[test]
fn display_prefix_suffix_requires_closed_keywords() {
    let source = include_str!("../fixtures/display-prefix-suffix.contract");
    let plan = compile(source);
    assert_eq!(admit(&plan).unwrap().missing, Default::default());
    assert_eq!(
        exact_core_plan::guard_calls(&plan),
        exact_core_plan::GUARD_CALLS
    );
    for value in [r#""grid""#, "name"] {
        let seed = source.replace(r#""none""#, value);
        let gaps = admit(&compile(&seed)).unwrap().missing;
        assert_eq!(
            gaps.get("style-binding.computed"),
            Some(&2),
            "{seed}: {gaps:?}"
        );
    }
}

#[test]
fn display_includes_requires_supported_values_on_both_branches() {
    let source = r#"component App:
  state tags = ["work"]
  state mode = "none"
  action setMode(value: string):
    mode = value
  view:
    view display=(tags.includes("work") ? "flex" : "none")
"#;
    for candidate in [
        source.replace("flex", "grid"),
        source.replace(r#": "none""#, ": mode"),
    ] {
        let missing = admit(&compile(&candidate)).unwrap().missing;
        assert_eq!(
            missing.get("style-binding.computed"),
            Some(&1),
            "{missing:?}"
        );
    }
    let plan = compile(source);
    assert_eq!(admit(&plan).unwrap().missing, Default::default());
    assert_eq!(
        exact_core_plan::guard_calls(&plan),
        exact_core_plan::GUARD_CALLS
    );
}

#[test]
fn display_length_guard_requires_closed_supported_alternatives() {
    let page = |fallback: &str| {
        compile(&format!(
            r#"component App:
  state query = "a"
  state mode = "none"
  action setMode(value: string):
    mode = value
  view:
    view display=(query.length > 0 ? "flex" : {fallback})
"#
        ))
    };
    let plan = page("\"none\"");
    assert_eq!(admit(&plan).unwrap().missing, Default::default());
    assert_eq!(
        exact_core_plan::guard_calls(&plan),
        exact_core_plan::GUARD_CALLS
    );
    for alternative in ["mode", "\"grid\""] {
        let missing = admit(&page(alternative)).unwrap().missing;
        assert_eq!(
            missing.get("style-binding.computed"),
            Some(&1),
            "{alternative}"
        );
    }
}
