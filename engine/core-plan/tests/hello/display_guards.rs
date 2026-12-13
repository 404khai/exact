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

#[test]
fn display_length_guard_cannot_prove_a_callers_display_keyword() {
    use exact_kernel_style::{PropId, StyleId};
    use exact_plan::{BindingKind, Plan};
    let mut plan = compile(
        r#"component App:
  view:
    column:
      Panel(query="", mode="grid")
      Panel(query="shown", mode="none")
component Panel(query: string, mode: string):
  view:
    view display="none":
      text (query.length > 0 ? "flex" : mode)
      text mode
      text (query.length > 0 ? "flex" : "none")
"#,
    );
    let display = plan
        .bindings
        .iter()
        .position(|b| {
            b.kind == BindingKind::Style
                && b.id == StyleId::Display as u16
                && exact_core_plan::literal_value(&plan, &b) == Some(exact_plan::Value::str("none"))
        })
        .unwrap();
    let mode = plan
        .derives
        .iter()
        .position(|d| plan.str(d.name).ends_with("::mode"))
        .unwrap();
    assert!(plan.derives[mode].unsettled);
    let expressions: Vec<_> = plan
        .bindings
        .iter()
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::Text as u16)
        .map(|b| b.expr)
        .collect();
    let none = plan.bindings.get(display).unwrap().expr;
    let [choice, prop, closed] = expressions[..] else {
        panic!("expected three text expressions")
    };
    plan.bindings.to_mut()[display].expr = closed;
    assert!(admit(&Plan::decode(&plan.encode()).unwrap())
        .unwrap()
        .missing
        .is_empty());
    // A caller can supply grid even when the body of the prop only returns supported keywords.
    for (expr, body) in [(prop, closed), (choice, none)] {
        plan.derives[mode].body = body;
        plan.bindings.to_mut()[display].expr = expr;
        let wire = Plan::decode(&plan.encode()).unwrap();
        let gaps = admit(&wire).unwrap().missing;
        assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
    }
}
