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

fn reject_display(plan: &exact_plan::Plan) {
    for flags in [0, exact_core_plan::CONTROLS] {
        let mut links = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
        links.property_mask |= flags;
        let gaps = links.admit(plan).unwrap().missing;
        assert_eq!(
            gaps.get("style-binding.computed"),
            Some(&1),
            "{flags}: {gaps:?}"
        );
    }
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
    let mut host = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
    host.property_mask |= exact_core_plan::CONTROLS;
    assert!(host.admit(&plan).unwrap().missing.is_empty());
    host.property_mask &= !exact_core_plan::GUARD_CALLS;
    let gaps = host.admit(&plan).unwrap().missing;
    assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
    for alternative in ["mode", "\"grid\""] {
        reject_display(&page(alternative));
    }
}

#[test]
fn display_length_guard_needs_styles_even_with_host_controls() {
    use exact_core_plan::{Links, CONTROLS, GUARD_CALLS};

    const HOST: Links = Links {
        styles: None,
        property_mask: (exact_core_link::DYNAMIC.property_mask | CONTROLS) & !GUARD_CALLS,
        ..exact_core_link::DYNAMIC
    };
    let source = r#"component App:
  state query = "a"
  view:
    view display=(query.length > 0 ? "flex" : "grid")
"#;
    let gaps = |source: &str| {
        HOST.in_column(exact_core_plan::StyleColumn::Web)
            .admit_linked::<true, { HOST.selection() }>(&compile(source))
            .unwrap()
            .missing
    };
    let plain = source.replace(r#"(query.length > 0 ? "flex" : "grid")"#, r#""flex""#);
    assert!(gaps(&plain).is_empty());
    for candidate in [source.to_owned(), source.replace("grid", "none")] {
        let missing = gaps(&candidate);
        assert_eq!(
            missing.get("style-binding.computed"),
            Some(&1),
            "{missing:?}"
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
    view display=(query.length > 0 ? "flex" : "none"):
      text (query.length > 0 ? "flex" : mode)
      text mode
      text "none"
"#,
    );
    assert!(admit(&plan).unwrap().missing.is_empty());
    let display = plan
        .bindings
        .iter()
        .position(|b| {
            b.kind == BindingKind::Style
                && b.id == StyleId::Display as u16
                && exact_core_plan::literal_value(&plan, &b).is_none()
        })
        .unwrap();
    let mode = plan
        .derives
        .iter()
        .position(|d| plan.str(d.name).ends_with("::mode"))
        .unwrap();
    assert!(plan.derives[mode].unsettled);
    let text: Vec<_> = plan
        .bindings
        .iter()
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::Text as u16)
        .collect();
    let [choice, prop, none] = text.as_slice() else {
        panic!("expected three text expressions")
    };
    let closed = plan.bindings.get(display).unwrap().expr;
    // A caller can supply grid even when the body of the prop only returns supported keywords.
    plan.derives[mode].body = none.expr;
    let wire = Plan::decode(&plan.encode()).unwrap();
    assert!(!exact_core_plan::closed_words(&wire, prop, |_| {}));
    for (expr, body) in [(prop.expr, closed), (choice.expr, none.expr)] {
        plan.derives[mode].body = body;
        plan.bindings.to_mut()[display].expr = expr;
        let wire = Plan::decode(&plan.encode()).unwrap();
        reject_display(&wire);
    }
}
