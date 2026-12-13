use super::{admit, compile, Plan};

#[test]
fn bound_block_display_requires_a_supported_layout_in_every_branch() {
    let source = r#"component App:
  state hidden = false
  state mode = "none"
  action setMode(value: string):
    mode = value
  view:
    view display=(hidden ? "none" : "block"):
      view height=12
      view height=16
"#;
    let gaps = |s: &str| admit(&compile(s)).unwrap().missing;
    for candidate in [
        source.replace(r#"? "none""#, "? mode"),
        source.replace(r#"? "none""#, r#"? "grid""#),
        source.replace(r#"? "none""#, r#"? "unset""#),
        source.replace(r#"? "none""#, r#"? "flex""#),
        source.replace("height=12", r#"width="max-content""#),
        source.replace("view display", r#"view width="fit-content" display"#),
        source.replace("view display", "main display"),
        source.replace(
            "view height=12",
            r#"list listStyle="none" width=100 margin-top=8"#,
        ),
        source.replace("view height=12", "if hidden:\n        view height=12"),
        source.replace("height=12", r#"position="absolute" align-self="center""#),
    ] {
        assert_eq!(
            gaps(&candidate).get("style-binding.computed"),
            Some(&1),
            "{candidate}"
        );
    }
    let plan = compile(source);
    assert_eq!(admit(&plan).unwrap().missing, Default::default());
    assert_eq!(exact_core_plan::solvers::<0>(&plan), (false, false));
    let links = exact_core_link::emit(&plan).unwrap();
    assert!(links.contains("driver_block_without_inline"));
    assert!(links.contains("Display::Block"));
    assert!(links.contains("Display::None"));
    const NO_BLOCK: exact_core_plan::StyleUnit = exact_core_plan::StyleUnit {
        block: None,
        ..*exact_core_link::DYNAMIC.styles.unwrap()
    };
    let mut stripped = exact_core_link::DYNAMIC;
    stripped.styles = Some(&NO_BLOCK);
    let missing = stripped.admit(&plan).unwrap().missing;
    assert_eq!(missing.get("style-binding.computed"), Some(&1));
    let mut themed = exact_plan::builder::PlanBuilder::from_plan(plan);
    themed.theme_token("block", "", "flex", 1, &[]);
    let missing = admit(&themed.finish().unwrap()).unwrap().missing;
    assert_eq!(missing.get("style-binding.computed"), Some(&1));
}

#[test]
fn bound_block_display_checks_slot_and_option_alternatives() {
    for fixture in [
        include_str!("../fixtures/display-toggle.contract"),
        include_str!("../fixtures/optional-display.contract"),
    ] {
        let plan = compile(&fixture.replace("flex", "block"));
        let missing = admit(&plan).unwrap().missing;
        assert!(missing.is_empty(), "{missing:?}");
        assert!(exact_core_link::emit(&plan)
            .unwrap()
            .contains("unsupported_blocks"));
    }
    let mut plan =
        compile("component App:\n  state mode = \"block\"\n  view:\n    view display=mode\n");
    plan.slots[0].persist = true;
    let missing = admit(&plan).unwrap().missing;
    assert_eq!(missing.get("style-binding.computed"), Some(&1));
}

#[test]
fn bound_block_display_refuses_a_caller_supplied_alternative() {
    use exact_kernel_style::StyleId;
    use exact_plan::BindingKind;
    let mut plan = compile(
        r#"component App:
  view:
    column:
      Panel(mode="grid", custom=true, wide=false)
      Panel(mode="none", custom=false, wide=true)
component Panel(mode: string, custom: bool, wide: bool):
  view:
    view display="block":
      text (custom ? mode : (wide ? "block" : "none"))
"#,
    );
    let display = plan
        .bindings
        .iter()
        .position(|b| b.kind == BindingKind::Style && b.id == StyleId::Display as u16)
        .unwrap();
    let nested = plan
        .bindings
        .iter()
        .find(|b| b.kind == BindingKind::Prop)
        .unwrap()
        .expr;
    // The caller supplies grid even when the prop's stored body says block.
    let mode = plan
        .derives
        .iter()
        .position(|row| plan.str(row.name).ends_with("::mode"))
        .unwrap();
    assert!(plan.derives[mode].unsettled);
    plan.derives[mode].body = plan.bindings.get(display).unwrap().expr;
    plan.bindings.to_mut()[display].expr = nested;
    let wire = Plan::decode(&plan.encode()).unwrap();
    let missing = admit(&wire).unwrap().missing;
    assert_eq!(
        missing.get("style-binding.computed"),
        Some(&1),
        "{missing:?}"
    );
}
