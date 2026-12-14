use super::{admit, compile};
#[path = "display_guards/flow.rs"]
mod flow;

#[test]
fn display_empty_guards_require_closed_keywords() {
    let source = r#"component App:
  state query = " "
  action edit(value: string):
    query = value
  view:
    view display=(query.trim().isEmpty() ? "flex" : "none")
"#;
    for seed in [
        source.replace(r#""none""#, r#""grid""#),
        source.replace(r#""none""#, "query"),
        source.replace(r#""none""#, "query.trim()"),
        source.replace("isEmpty()", r#"toLowerCase() == "x""#),
    ] {
        let gaps = admit(&compile(&seed)).unwrap().missing;
        assert_eq!(
            gaps.get("style-binding.computed"),
            Some(&1),
            "{seed}: {gaps:?}"
        );
    }
    for guard in [
        r#"query.trim() == """#,
        "query.isEmpty()",
        "query.trim().isEmpty()",
        r#"query.trim().endsWith("x")"#,
    ] {
        let plan = compile(&source.replace("query.trim().isEmpty()", guard));
        assert_eq!(admit(&plan).unwrap().missing, Default::default(), "{guard}");
        assert_eq!(
            exact_core_plan::guard_calls(&plan),
            exact_core_plan::GUARD_CALLS
        );
    }
}

#[test]
fn display_first_requires_closed_keywords_and_a_supported_call() {
    let source = include_str!("../fixtures/display-first.contract");
    for seed in [
        source.replace(r#""none""#, r#""grid""#),
        source.replace(r#""none""#, r#"(first(items) ?? "none")"#),
        source.replace("first(items)", "items.at(0)"),
    ] {
        let gaps = admit(&compile(&seed)).unwrap().missing;
        assert_eq!(
            gaps.get("style-binding.computed"),
            Some(&2),
            "{seed}: {gaps:?}"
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
    let mut sites = Vec::new();
    let gaps = host
        .admit_with_binding_sites(&plan, |id, key| {
            if key == "style-binding.computed" {
                sites.push(plan.binding(id));
            }
        })
        .unwrap()
        .missing;
    assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].kind, exact_plan::BindingKind::Style);
    assert_eq!(sites[0].id, exact_kernel_style::StyleId::Display as u16);
    assert!(sites[0].written);
    for alternative in ["mode", "\"grid\""] {
        reject_display(&page(alternative));
    }
}

#[test]
fn masking_display_guards_preserves_open_text_colours() {
    const LINKS: exact_core_plan::Links = exact_core_plan::Links {
        property_mask: exact_core_link::DYNAMIC.property_mask & !exact_core_plan::GUARD_CALLS,
        ..exact_core_link::DYNAMIC
    };
    let plan = compile(
        r##"component App:
  state query = "a"
  view:
    text "Result" color=(query.includes("a") ? "#111111" : "#222222")
"##,
    );
    let links = LINKS.in_column(exact_core_plan::StyleColumn::Web);
    let selected = links
        .admit_linked::<true, { LINKS.selection() }>(&plan)
        .unwrap();
    assert!(selected.missing.is_empty(), "{:?}", selected.missing);
    assert_eq!(links.admit(&plan).unwrap().missing, selected.missing);
}

#[test]
fn display_length_guard_needs_one_writer_even_with_host_controls() {
    super::grid_columns::check_one_writer(
        r#"component App:
  state query = "shown"
  view:
    view display="flex":
      view display=(query.length > 0 ? "flex" : "none")
"#,
        exact_kernel_style::StyleId::Display,
    );
}

#[test]
fn display_length_guard_checks_inactive_keywords_against_the_theme() {
    use exact_core_plan::StyleColumn;
    for (query, inactive) in [("", "flex"), ("shown", "none")] {
        let plan = compile(&format!(
            r#"component App:
  state query = "{query}"
  view:
    view display="block":
      for name, i in [query] key=i:
        view height=24 display=(name.length > 0 ? "flex" : "none")
"#
        ));
        let themed = |name| {
            let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
            builder.theme_entry(name, "", "#123456");
            builder.finish().unwrap()
        };
        let unrelated = themed("accent");
        assert!(admit(&unrelated).unwrap().missing.is_empty());
        exact_core_link::emit(&unrelated).unwrap();
        let conflict = themed(inactive);
        reject_display(&conflict);
        let development = exact_core_link::development(&conflict, StyleColumn::Web, false);
        let missing = development.admit(&conflict).unwrap().missing;
        assert_eq!(missing.get("style-binding.computed"), Some(&1));
        assert!(exact_core_link::emit(&conflict).is_err());
    }
}

#[test]
fn display_length_guard_refuses_length_tokens_before_the_keyword_is_parsed() {
    use exact_core_plan::StyleColumn;
    for (query, word) in [("", "flex"), ("shown", "none")] {
        let plan = compile(&format!(
            r#"component App:
  state query = "{query}"
  view:
    view display=(query.length > 0 ? "flex" : "none")
"#
        ));
        let themed = |kind, value| {
            let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
            builder.theme_token(word, "", value, kind, &[]);
            builder.finish().unwrap()
        };
        let number = themed(2, "12");
        assert!(admit(&number).unwrap().missing.is_empty());
        let links = exact_core_link::linked_styles(&number).unwrap();
        assert!(!links.contains(r#""12""#), "{links}");
        exact_core_link::emit(&number).unwrap();
        let length = themed(1, "12px");
        reject_display(&length);
        assert!(exact_core_link::emit(&length).is_err());
        for plan in [
            length,
            themed(1, if word == "flex" { "none" } else { "flex" }),
        ] {
            let links = exact_core_link::development(&plan, StyleColumn::Web, false);
            let missing = links.admit(&plan).unwrap().missing;
            assert_eq!(
                missing.get("style-binding.computed"),
                Some(&1),
                "{word}: {missing:?}"
            );
        }
    }
}

#[test]
fn display_theme_collisions_follow_the_retained_interval() {
    for before in ["", "      if shown:\n        view display=\"block\"\n"] {
        let plan = compile(&format!(
            r#"component App:
  state shown = true
  view:
    view display="block":
{before}      view display="block":
        view display=(shown ? "flex" : "none")
      if shown:
        view display="block"
"#
        ));
        let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan);
        builder.theme_entry("flex", "", "#123456");
        let plan = builder.finish().unwrap();
        if before.is_empty() {
            let missing = admit(&plan).unwrap().missing;
            assert!(missing.is_empty(), "{missing:?}");
            exact_core_link::emit(&plan).unwrap();
        } else {
            reject_display(&plan);
            assert!(exact_core_link::emit(&plan).is_err());
        }
    }
}

#[test]
fn display_length_guard_keeps_its_choice_when_the_design_changes() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::{PlanRef, StyleColumn};

    let column = StyleColumn::Web;
    for (source, token) in [
        (include_str!("../fixtures/display-length.contract"), "flex"),
        (
            include_str!("../fixtures/display-length-row.contract"),
            "accent",
        ),
    ] {
        let plan = compile(source);
        let design = |colour| {
            let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
            builder.theme_entry(token, "", colour);
            builder.finish().unwrap()
        };
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut session = super::boot(&design("#123456"), 1, space, column).unwrap();
        let root = session.reader().node_at(0).unwrap().id;
        let panel = session.reader().child_order(root).get(0).unwrap();
        for (colour, height) in [("#abcdef", 0), ("#123456", 24 * 64)] {
            session.action(exact_plan::ActionsId(0), &[]).unwrap();
            let next = PlanRef::new(design(colour));
            session
                .replace_design_plan(next, exact_core_link::dynamic(column), &[root])
                .unwrap();
            let scene = session.reader();
            assert_eq!(scene.child_order(root).get(0), Some(panel));
            assert_eq!(
                scene.get(panel).unwrap().layout.unwrap().rect.height,
                height
            );
            if token == "flex" {
                let label = scene.child_order(panel).get(0).unwrap();
                assert_eq!(scene.get(label).unwrap().text, "#123456");
            }
        }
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
    let grid = r#"component App:
  state wide = false
  view:
    view display="grid" grid-template-columns=(wide ? "1fr 1fr" : "1fr")
"#;
    assert!(admit(&compile(grid)).unwrap().missing.is_empty());
    for candidate in [source, &source.replace("grid", "none"), grid] {
        let missing = gaps(candidate);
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

fn component_free_links() -> exact_core_plan::Links {
    use exact_core_link::DYNAMIC;
    use exact_core_plan::{display_in_scope, StyleUnit};
    const STYLES: StyleUnit = StyleUnit {
        display_scope: Some(display_in_scope::<false>),
        ..*DYNAMIC.styles.unwrap()
    };
    exact_core_plan::Links {
        styles: Some(&STYLES),
        ..DYNAMIC
    }
}

#[test]
fn display_length_guard_checks_the_frame_of_each_read() {
    use exact_core_plan::{StyleColumn, CONTROLS};
    use exact_plan::Plan;
    let mut plan = compile(
        r#"component App:
  state query = "shown"
  view:
    view:
      if true:
        view
      view display=(query.length > 1 && query.length < 8 ? "flex" : "none")
"#,
    );
    let column = StyleColumn::Web;
    super::boot(&plan, 1, Default::default(), column).unwrap();
    plan.slots[0].owner = Some(plan.regions[0].arms.iter().next().unwrap());
    let (index, outside) = plan
        .nodes
        .iter()
        .enumerate()
        .find(|(_, n)| n.parent.is_some() && n.arm.is_none())
        .unwrap();
    let shared = outside.bindings;
    let inside = plan.nodes.iter().position(|n| n.arm.is_some()).unwrap();
    // The first use can read the slot. Caching that answer by binding
    // would let the sibling outside the arm read it too.
    assert!(inside < index);
    plan.nodes.to_mut()[inside].bindings = shared;
    let wire = Plan::decode(&plan.encode()).unwrap();
    let binding = shared.iter().next().unwrap();
    let key = "style-binding.computed";
    let links = exact_core_link::dynamic(column);
    let mut controls = links;
    controls.property_mask |= CONTROLS;
    for links in [links, controls, component_free_links()] {
        let mut sites = Vec::new();
        let gaps = links
            .admit_with_binding_sites(&wire, |id, reason| {
                if reason == key {
                    sites.push(id);
                }
            })
            .unwrap()
            .missing;
        assert_eq!(gaps.get(key), Some(&1), "{gaps:?}");
        assert_eq!(sites, [binding]);
    }
    let boot = super::boot(&wire, 1, Default::default(), column).err();
    assert!(boot.as_deref().is_some_and(|s| s.contains(key)), "{boot:?}");
    assert!(exact_core_link::emit(&wire).is_err());

    let mut local = wire;
    local.nodes.to_mut()[index].bindings.len = 0;
    assert!(component_free_links()
        .admit(&local)
        .unwrap()
        .missing
        .is_empty());
    super::boot(&local, 1, Default::default(), column).unwrap();
    exact_core_link::emit(&local).unwrap();

    let mut init = exact_plan::asm::Asm::new();
    init.load_item(0);
    let mut builder = exact_plan::builder::PlanBuilder::from_plan(local);
    let body = builder.code(init);
    builder.set_slot_init(exact_plan::SlotsId(0), body);
    let wire = builder.finish().unwrap();
    reject_display(&wire);
    assert_eq!(
        component_free_links()
            .admit(&wire)
            .unwrap()
            .missing
            .get(key),
        Some(&1)
    );
    assert!(exact_core_link::emit(&wire).is_err());
}

#[test]
fn display_length_guard_checks_derived_inputs_in_their_own_frame() {
    let mut plan = compile(
        r#"component App:
  state query = "shown"
  derive shown = query.length > 0
  derive choice = shown ? "flex" : "none"
  view:
    view:
      if true:
        view display=choice
"#,
    );
    assert!(admit(&plan).unwrap().missing.is_empty());
    let mut late = plan.clone();
    late.slots[0].late = true;
    for at_read in [false, true] {
        late.derives[0].unsettled = at_read;
        reject_display(&exact_plan::Plan::decode(&late.encode()).unwrap());
    }
    late.derives[1].unsettled = true;
    super::boot(
        &late,
        1,
        Default::default(),
        exact_core_plan::StyleColumn::Web,
    )
    .unwrap();

    // The view runs inside the arm, but both derives run at the root.
    plan.slots[0].owner = Some(plan.regions[0].arms.iter().next().unwrap());
    let wire = exact_plan::Plan::decode(&plan.encode()).unwrap();
    reject_display(&wire);
    assert!(exact_core_link::emit(&wire).is_err());
}

#[test]
fn display_length_guard_reads_the_caller_in_a_slot_fill() {
    let mut plan = contract::compile_at_tier(
        r#"component App:
  view:
    column:
      for item in range(2) key=item:
        Panel()
        Panel()
component Panel:
  state query = "shown"
  view:
    Wrapper():
      view display=(query.length > 0 ? "flex" : "none")
component Wrapper:
  slot
  view:
    view:
      children
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    let fill = plan
        .component_use_frames
        .iter()
        .find_map(|u| u.slot_arm)
        .unwrap();
    assert!(plan.slots[0].owner.is_some());
    assert_ne!(plan.slots[0].owner, Some(fill));
    super::boot(
        &plan,
        1,
        Default::default(),
        exact_core_plan::StyleColumn::Web,
    )
    .unwrap();
    let links = exact_core_link::emit(&plan).unwrap();
    assert!(links.contains("display_in_scope::<true>"));
    let mut themed = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
    themed.theme_entry("none", "", "#123456");
    let conflict = themed.finish().unwrap();
    let missing = admit(&conflict).unwrap().missing;
    assert_eq!(
        missing.get("style-binding.computed"),
        Some(&2),
        "{missing:?}"
    );
    assert!(exact_core_link::emit(&conflict).is_err());
    plan.slots[0].owner = Some(fill);
    reject_display(&exact_plan::Plan::decode(&plan.encode()).unwrap());
}

#[test]
fn display_length_guard_needs_the_frame_reader_for_component_state() {
    let mut plan = contract::compile_at_tier(
        r#"component App:
  view:
    column:
      Panel()
      Panel()
component Panel:
  state query = "shown"
  view:
    view display=(query.length > 0 ? "flex" : "none")
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    assert!(plan.slots[0].owner.is_some());
    assert!(admit(&plan).unwrap().missing.is_empty());
    let gaps = component_free_links().admit(&plan).unwrap().missing;
    assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
    plan.component_def_frames.clear();
    plan.component_use_frames.clear();
    let wire = exact_plan::Plan::decode(&plan.encode()).unwrap();
    reject_display(&wire);
}

#[test]
fn display_length_guard_reads_a_late_slot_through_a_direct_alias() {
    use exact_core_plan::StyleColumn;
    for guard in ["alias.length > 0", "alias.isEmpty()"] {
        let source = format!(
            r#"component App:
  state query = "a"
  derive alias = query
  view:
    view display=({guard} ? "flex" : "none")
"#
        );
        let late = |s: &str| {
            let mut plan = compile(s);
            plan.slots[0].late = true;
            exact_plan::Plan::decode(&plan.encode()).unwrap()
        };
        let alias = late(&source);
        super::boot(&alias, 1, Default::default(), StyleColumn::Web).unwrap();
        exact_core_link::emit(&alias).unwrap();
        let settled = late(
            &source
                .replace(guard, "visible")
                .replace("  view:", &format!("  derive visible = {guard}\n  view:")),
        );
        reject_display(&settled);
        assert!(exact_core_link::emit(&settled).is_err());
    }
}

#[test]
fn display_length_guard_requires_the_named_row_or_match_input() {
    use exact_plan::{Opcode, Plan};
    for source in [
        include_str!("../fixtures/display-length-row.contract"),
        include_str!("../fixtures/display-length-fill.contract"),
    ] {
        let plan = compile(source);
        let expr = plan
            .bindings
            .iter()
            .find(|b| {
                b.kind == exact_plan::BindingKind::Style
                    && plan.code(b.expr)[0] == Opcode::LoadItem as u8
            })
            .unwrap()
            .expr;
        super::boot(
            &plan,
            1,
            Default::default(),
            exact_core_plan::StyleColumn::Web,
        )
        .unwrap();
        for (op, depth) in [
            (Opcode::LoadItem, 1),
            (Opcode::LoadIndex, 1),
            (Opcode::LoadBound, 0),
            (Opcode::LoadParam, 0),
            (Opcode::LoadLocal, 0),
        ] {
            let mut changed = plan.clone();
            let start = expr.offset as usize;
            changed.code.to_mut()[start..start + 3].copy_from_slice(&[op as u8, depth, 0]);
            let wire = Plan::decode(&changed.encode()).unwrap();
            reject_display(&wire);
            assert!(exact_core_link::emit(&wire).is_err());
        }
    }
}

#[test]
fn display_length_guard_reads_the_matching_enclosing_frame() {
    let source = r#"component App:
  state query = some("visible")
  view:
    column:
      for name, i in ["visible"] key=i:
        match query:
          some(value):
            view display=(value.length > 0 ? "flex" : "none")
          none:
            view display=(name.length > 0 ? "flex" : "none")
"#;
    for input in ["value.length", "name.length", "i"] {
        let plan = compile(&source.replace("value.length", input));
        super::boot(
            &plan,
            1,
            Default::default(),
            exact_core_plan::StyleColumn::Web,
        )
        .unwrap();
        exact_core_link::emit(&plan).unwrap();
    }

    let mut plan = compile(source);
    let display = |op| {
        plan.bindings
            .iter()
            .enumerate()
            .find(|(_, b)| {
                b.kind == exact_plan::BindingKind::Style && plan.code(b.expr)[0] == op as u8
            })
            .unwrap()
    };
    let (_, some) = display(exact_plan::Opcode::LoadBound);
    let (none, _) = display(exact_plan::Opcode::LoadItem);
    plan.bindings.to_mut()[none].expr = some.expr;
    reject_display(&exact_plan::Plan::decode(&plan.encode()).unwrap());
}

#[test]
fn display_length_guard_checks_each_argument_in_its_callers_frame() {
    use exact_plan::Plan;

    for (relay, argument) in [(false, "query"), (false, "alias"), (true, "alias")] {
        let mut source = r#"component App:
  state query = "available"
  derive alias = query
  view:
    column:
      Panel(query="fixed")
      Panel(query=alias)
component Panel(query: string):
  view:
    view display=(query.length > 0 ? "flex" : "none")
"#
        .replace("query=alias", &format!("query={argument}"));
        if relay {
            source = source.replace("      Panel(", "      Relay(");
            source.push_str(
                r#"component Relay(query: string):
  view:
    column:
      Panel(query=query)
      Panel(query="fixed")
"#,
            );
        }
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_defs.len(), if relay { 2 } else { 1 });
        super::boot(
            &plan,
            1,
            Default::default(),
            exact_core_plan::StyleColumn::Web,
        )
        .unwrap();
        exact_core_link::emit(&plan).unwrap();
        plan.slots[0].owner = Some(plan.component_defs[0].arm);
        let wire = Plan::decode(&plan.encode()).unwrap();
        reject_display(&wire);
        assert!(exact_core_link::emit(&wire).is_err());
    }
}

#[test]
fn display_length_guard_needs_the_callers_frame_for_a_derive_in_a_fill() {
    use exact_core_plan::StyleColumn;
    for (guard, inner, needs_frame) in [
        ("query.length > 0", "ok", false),
        ("ok", "ok", true),
        ("nested", "query.length > 0", false),
        ("nested", "ok", true),
    ] {
        let source = format!(
            r#"component App:
  view:
    column:
      Panel(query="a")
      Panel(query="")
component Panel(query: string):
  derive ok = query.length > 0
  derive nested = {inner}
  view:
    column:
      if true:
        Wrapper():
          view display=({guard} ? "flex" : "none")
component Wrapper:
  slot
  view:
    view:
      children
"#
        );
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        if guard == "nested" {
            // Move the alias into the conditional arm. Its owner is available
            // even when the derive it reads needs a missing component frame.
            let arm = plan
                .component_use_frames
                .iter()
                .find_map(|f| {
                    f.slot_arm
                        .map(|_| plan.component_use(f.use_id).arm.unwrap())
                })
                .unwrap();
            let i = plan
                .derives
                .iter()
                .position(|d| plan.str(d.name) == "nested")
                .unwrap();
            plan.derives[i].owner = Some(arm);
        }
        let mut plan = exact_plan::Plan::decode(&plan.encode()).unwrap();
        super::boot(&plan, 1, Default::default(), StyleColumn::Web).unwrap();
        exact_core_link::emit(&plan).unwrap();

        let caller = plan
            .component_uses
            .iter()
            .find(|u| u.args.len != 0)
            .unwrap()
            .def;
        plan.component_def_frames.retain(|f| f.def != caller);
        plan.component_use_frames.retain(|f| f.slot_arm.is_some());
        let wire = exact_plan::Plan::decode(&plan.encode()).unwrap();
        if needs_frame {
            reject_display(&wire);
            assert!(exact_core_link::emit(&wire).is_err());
        } else {
            super::boot(&wire, 1, Default::default(), StyleColumn::Web).unwrap();
            exact_core_link::emit(&wire).unwrap();
        }
    }
}

#[test]
fn display_length_guard_follows_argument_timing_and_ignores_the_placeholder() {
    use exact_core_plan::StyleColumn;
    use exact_plan::{Opcode, Plan};

    let mut plan = compile(
        r#"component App:
  state query = "a"
  derive shown = query.length > 0
  view:
    column:
      Panel(flag=shown)
      Panel(flag=false)
      for item, i in [true, false] key=i:
        if item:
          text "row"
component Panel(flag: bool):
  view:
    view display=(flag ? "flex" : "none")
"#,
    );
    let shown = plan
        .derives
        .iter()
        .position(|d| plan.str(d.name) == "shown")
        .unwrap();
    assert!(!plan.derives[shown].unsettled);
    plan.slots[0].late = true;
    let wire = Plan::decode(&plan.encode()).unwrap();
    reject_display(&wire);
    assert!(exact_core_link::emit(&wire).is_err());

    // Only the supplied argument runs. The placeholder would require an unrelated loop.
    plan.derives[shown].unsettled = true;
    let prop = plan.component_defs[0].props.start as usize;
    let placeholder = plan.derives[prop].body;
    plan.derives[prop].body = plan
        .regions
        .iter()
        .find(|r| plan.code(r.subject)[0] == Opcode::LoadItem as u8)
        .unwrap()
        .subject;
    let wire = Plan::decode(&plan.encode()).unwrap();
    super::boot(&wire, 1, Default::default(), StyleColumn::Web).unwrap();
    exact_core_link::emit(&wire).unwrap();

    // A second definition can reuse the body. Its caller must also supply the prop.
    assert_eq!(plan.component_defs.len(), 1);
    plan.component_defs.push(plan.component_defs[0].clone());
    plan.component_uses[1].def = exact_plan::ComponentDefsId(1);
    let wire = Plan::decode(&plan.encode()).unwrap();
    super::boot(&wire, 1, Default::default(), StyleColumn::Web).unwrap();
    exact_core_link::emit(&wire).unwrap();
    plan.component_defs[1].props.len = 0;
    plan.component_uses[1].args.len = 0;
    let wire = Plan::decode(&plan.encode()).unwrap();
    reject_display(&wire);
    assert!(exact_core_link::emit(&wire).is_err());

    // When every call omits the prop, its declared placeholder is still not a value.
    plan.derives[prop].body = placeholder;
    plan.component_uses[0].def = exact_plan::ComponentDefsId(1);
    plan.component_uses[0].args.len = 0;
    let wire = Plan::decode(&plan.encode()).unwrap();
    assert!(super::boot(&wire, 1, Default::default(), StyleColumn::Web).is_err());
    reject_display(&wire);
    assert!(exact_core_link::emit(&wire).is_err());

    // A body with no calls still cannot use the placeholder to prove a guard.
    plan.component_uses.clear();
    let wire = Plan::decode(&plan.encode()).unwrap();
    reject_display(&wire);
    assert!(exact_core_link::emit(&wire).is_err());
}

#[test]
fn display_length_guard_accepts_a_prop_computed_before_a_fill() {
    let mut plan = contract::compile_at_tier(
        r#"component App:
  view:
    column:
      Panel(query="a")
      Panel(query="")
component Panel(query: string):
  derive ok = query.length > 0
  view:
    column:
      Relay(visible=ok)
component Relay(visible: bool):
  view:
    column:
      Wrapper():
        view display=(visible ? "flex" : "none")
component Wrapper:
  slot
  view:
    view:
      children
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    let panel = plan
        .component_uses
        .iter()
        .find(|u| u.arm.is_none())
        .unwrap()
        .def;
    plan.component_def_frames.retain(|f| f.def != panel);
    plan.component_use_frames
        .retain(|f| plan.component_uses[f.use_id.0 as usize].def != panel);
    let wire = exact_plan::Plan::decode(&plan.encode()).unwrap();
    super::boot(
        &wire,
        1,
        Default::default(),
        exact_core_plan::StyleColumn::Web,
    )
    .unwrap();
    exact_core_link::emit(&wire).unwrap();
}

fn window_in_component(plan: &mut exact_plan::Plan) -> exact_plan::Plan {
    // The compiler inlines components containing a list. Give the retained
    // component the inactive list's window policy on the wire.
    let owner = plan.component_def(plan.component_uses[0].def).arm;
    let nodes = plan.nodes.to_mut();
    let body = nodes
        .iter()
        .position(|n| n.arm == Some(owner) && n.parent.is_none())
        .unwrap();
    let list = nodes
        .iter()
        .position(|n| n.node_type == exact_schema::NodeType::List as u8)
        .unwrap();
    let original = nodes[body].clone();
    nodes[body].bindings = nodes[list].bindings;
    nodes[body].node_type = nodes[list].node_type;
    nodes[list].bindings = original.bindings;
    nodes[list].node_type = original.node_type;
    exact_plan::Plan::decode(&plan.encode()).unwrap()
}

#[test]
fn window_fill_uses_the_latest_captured_argument_on_edit_and_scroll() {
    assert_eq!([100, 10_000].map(edit_window_label), [0, 0]);
}

fn captured_window(count: usize, rows: &str) -> exact_core_plan::Session {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;

    let source = r#"component App:
  state word = "old"
  state extra = false
  state status = "waiting"
  action edit:
    word = "new"
  action start:
    status = "started"
  view:
    column:
      Panel(query=`Current value is ${word}`, size=100)
      text status testId="status"
      if extra:
        Panel(query="", size=1)
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(query: string, size: number):
  state local = true
  view:
    view:
      for k in range(100) key=k:
        view width=160 height=24:
          Wrapper():
            text query testId=`label-${k}`
          Wrapper()
component Wrapper:
  slot
  view:
    view:
      children
"#;
    let source = source
        .replace("size=100", &format!("size={count}"))
        .replace("range(100) key=k", rows);
    let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
    let def = plan.component_uses[0].def;
    assert!(plan.def_frame(def).is_some());
    assert_eq!(plan.str(plan.component_def(def).name), "Panel");
    assert_eq!(plan.component_slots.len(), 1);
    let wire = window_in_component(&mut plan);
    exact_core_link::emit(&wire).unwrap();
    let space = Constraints::new(320 * 64, 640 * 64);
    super::boot(&wire, 1, space, StyleColumn::Web).unwrap()
}

#[test]
fn window_membership_and_keys_follow_the_captured_argument() {
    let mut live = captured_window(
        2,
        r#"(query == "Current value is old" ? [0] : [0, 1]) key=k"#,
    );
    let first = live.target("label-0").unwrap();
    assert!(live.target("label-1").is_none());
    live.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert_eq!(live.target("label-0"), Some(first));
    assert!(live.target("label-1").is_some());

    let mut live = captured_window(2, "range(size) key=`${query}-${k}`");
    let first = live.target("label-0").unwrap();
    live.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert_ne!(live.target("label-0").unwrap(), first);
}

fn edit_window_label(count: usize) -> u64 {
    let mut live = captured_window(count, "range(size) key=k");
    let port = live.target("port").unwrap();
    let first = live.target("label-0").unwrap();
    let text =
        |s: &exact_core_plan::Session, id| s.reader().get(id).unwrap().text.try_string().unwrap();
    assert_eq!(text(&live, first), "Current value is old");
    assert!(live.target("label-99").is_none());
    let before = live.core().table_work().read().rows_rendered;
    live.action(exact_plan::ActionsId(1), &[]).unwrap();
    assert_eq!(text(&live, live.target("status").unwrap()), "started");
    // Only the port and its status label belong to the enclosing render.
    let rendered = live.core().table_work().read().rows_rendered - before;
    assert!(
        rendered <= 2,
        "{rendered} nodes rendered for a status change"
    );
    let before = live.core().table_work().read().rows_visited;
    live.action(exact_plan::ActionsId(0), &[]).unwrap();
    let visits = live.core().table_work().read().rows_visited - before;
    let edited = text(&live, first);
    while let Some(r) = live.take_revision() {
        live.acknowledge(r.epoch).unwrap();
    }
    live.report_window(port, 2400.).unwrap();
    let last = live.target("label-99").unwrap();
    assert_eq!(
        [edited, text(&live, last)],
        ["Current value is new", "Current value is new"]
    );
    visits
}

#[test]
fn display_window_initializes_a_new_rows_local_from_the_enclosing_call() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;

    let source = r#"component App:
  state extra = false
  view:
    column:
      Panel(query="hello")
      if extra:
        Panel(query="")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(query: string):
  state word = query
  state initial = word
  view:
    view:
      for k in range(100) key=k:
        view width=160 height=24:
          text initial display=(initial.length > 0 ? "flex" : "none") testId=`label-${k}`
"#;
    let tabbed = source.replacen(
        "    column:",
        r#"    column navigationKey="none" navigationBack="back" position="relative":
      column position="static" role="tabpanel" id="panel" height=0:
        view height=0"#,
        1,
    );
    for (source, panels) in [(source, 0), (tabbed.as_str(), 1)] {
        let mut plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(exact_core_plan::tab_panels(&plan), panels);
        let def = plan.component_uses[0].def;
        let owner = plan.component_def(def).arm;
        let row = plan.regions.iter().find(|r| r.arm == Some(owner)).unwrap();
        // Give each row its own initial value, captured from the panel's word.
        let frame = plan
            .component_def_frames
            .iter_mut()
            .find(|f| f.def == def)
            .unwrap();
        assert_eq!(frame.slots.len, 2);
        frame.slots.len = 1;
        plan.slots[frame.slots.start as usize + 1].owner = row.arms.iter().next();
        let wire = window_in_component(&mut plan);
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = super::boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let port = live.target("port").unwrap();
        assert!(live.target("label-99").is_none());
        for (offset, name) in [(0., "label-0"), (2400., "label-99"), (0., "label-0")] {
            while let Some(r) = live.take_revision() {
                live.acknowledge(r.epoch).unwrap();
            }
            live.report_window(port, offset).unwrap();
            let label = live.target(name).unwrap();
            assert_eq!(live.reader().get(label).unwrap().text, "hello");
        }
    }
}

#[test]
fn display_window_requires_inputs_that_survive_scroll() {
    use exact_core_plan::StyleColumn;
    use exact_plan::Plan;

    let source = r#"component App:
  state extra = false
  view:
    column:
      Panel(query="hello")
      if extra:
        Panel(query="")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(query: string):
  view:
    view:
      for k in range(100) key=k:
        view width=160 height=24 testId=`row-${k}`:
          view height=12 display=(query.length > 0 ? "flex" : "none")
"#;
    let panel = "component Panel(query: string):";
    let local = source.replace(panel, &format!("{panel}\n  state word = \"hi\""));
    let derived = local.replace(
        "  state word = \"hi\"",
        "  state word = \"hi\"\n  derive ok = word.length > 0",
    );
    let derived = derived.replace(
        "display=(query.length > 0",
        "testId=`guard-${k}` display=(ok",
    );
    let independent = derived
        .replace(panel, "component Panel:")
        .replace(r#"Panel(query="hello")"#, "Panel()")
        .replace(r#"Panel(query="")"#, "Panel()");
    // The second call supplies children. The shared body must be safe at both sites.
    let with_fill = independent
        .replace(
            "        Panel()",
            "        Panel():\n          view height=8",
        )
        .replace("component Panel:", "component Panel:\n  slot")
        .replace("      for k in", "      children\n      for k in");
    let forwarded = source.replace(
        "          view height=12 display=(query.length > 0 ?",
        r#"          Tile(word=query)
          Tile(word=query)
component Tile(word: string):
  view:
    view height=12 display=(word.length > 0 ?"#,
    );
    let initial = forwarded
        .replace(
            "component Tile(word: string):",
            "component Tile(word: string):\n  state initial = word",
        )
        .replace("display=(word.length", "display=(initial.length");
    let lazy = forwarded
        .replace(panel, &format!("{panel}\n  state word = \"hi\""))
        .replace("Tile(word=query)", "Tile(word=word)");
    let framed = lazy.replace(
        "component Tile(word: string):",
        "component Tile(word: string):\n  state selected = true",
    );
    for (source, replayable) in [
        (source.to_owned(), false),
        // A framed Panel captures query even when no row reads its local word.
        (local.clone(), true),
        (independent.replace("state word =", "derive word ="), true),
        (independent, true),
        (with_fill, false),
        // The compiler drops unused arguments. Initializing word from query retains it.
        (derived.clone(), true),
        (
            derived.replace("state word = \"hi\"", "state word = query"),
            true,
        ),
        (forwarded, true),
        (initial.clone(), true),
        (
            initial.replace(
                "state initial = word",
                "state seed = word\n  state initial = seed",
            ),
            true,
        ),
        (
            initial.replace("Tile(word=query)", "Tile(word=\"ok\")"),
            true,
        ),
        (lazy.clone(), true),
        (
            lazy.replace("state word = \"hi\"", "state word = query"),
            true,
        ),
        (
            framed.replace("state word = \"hi\"", "state word = query"),
            true,
        ),
        (source.replace("query.length", "[k].length"), true),
        (local.replace("query.length", "word.length"), true),
    ] {
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        exact_core_link::emit(&plan).unwrap();
        let owner = plan.component_def(plan.component_uses[0].def).arm;
        let has_derive = source.contains("derive ok");
        let check = |wire: Plan, replayable: bool| {
            if replayable {
                exact_core_link::emit(&wire).unwrap();
                let mut live = super::boot(
                    &wire,
                    1,
                    exact_core::layout_seam::Constraints::new(320 * 64, 640 * 64),
                    StyleColumn::Web,
                )
                .unwrap();
                let port = live.target("port").unwrap();
                assert!(live.target("row-99").is_none());
                while let Some(revision) = live.take_revision() {
                    live.acknowledge(revision.epoch).unwrap();
                }
                live.report_window(port, 2400.).unwrap();
                assert!(live.target("row-99").is_some());
                if has_derive {
                    let guard = live.target("guard-99").unwrap();
                    let scene = live.reader();
                    assert_eq!(
                        scene.get(guard).unwrap().layout.unwrap().rect.height,
                        12 * 64
                    );
                }
            } else {
                reject_display(&wire);
                assert!(exact_core_link::emit(&wire).is_err());
                let mut host = exact_core_link::dynamic(StyleColumn::Web);
                host.property_mask |= exact_core_plan::CONTROLS;
                host.property_mask &= !exact_core_plan::WINDOWS;
                let gaps = host.admit(&wire).unwrap().missing;
                assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
                assert!(exact_core_plan::boot_selected(
                    &wire,
                    1,
                    Default::default(),
                    "/",
                    0.,
                    host
                )
                .is_err());
            }
        };
        check(window_in_component(&mut plan), replayable);
        // Without the panel's capture, a tile cannot initialize its state
        // from the panel's argument on scroll, even through another slot.
        if source.contains("Tile(word=query)") && source.contains("state initial =") {
            assert_eq!(plan.component_def_frames.len(), 2);
            let panel = plan.component_uses[0].def;
            plan.component_def_frames.retain(|f| f.def != panel);
            check(Plan::decode(&plan.encode()).unwrap(), false);
        }
        if has_derive {
            let i = plan
                .derives
                .iter()
                .position(|d| plan.str(d.name) == "ok")
                .unwrap();
            // A row-owned derive also needs the carrier frame to reach the slot.
            let row = plan.regions.iter().find(|r| r.arm == Some(owner)).unwrap();
            plan.derives[i].owner = row.arms.iter().next();
            check(Plan::decode(&plan.encode()).unwrap(), replayable);
        }
    }
}

const WINDOW_OUTLET: &str = r#"component App:
  state query = "hello"
  state extra = false
  view:
    column:
      Panel():
        view height=12 display=(query.length > 0 ? "flex" : "none")
      if extra:
        Panel():
          view height=8
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24:
          for t in range(1) key=t:
            view height=24
component Panel:
  slot
  view:
    view:
      for k in range(100) key=k:
        view width=160 height=24:
          children
"#;

#[test]
fn display_window_cannot_drop_a_callers_slot_fill() {
    use exact_core_plan::{StyleColumn, CONTROLS, WINDOWS};
    let mut plan =
        contract::compile_at_tier(WINDOW_OUTLET, contract::ComponentTier::Frames).unwrap();
    assert_eq!(plan.component_slots.len(), 1);
    super::boot(&plan, 1, Default::default(), StyleColumn::Web).unwrap();
    exact_core_link::emit(&plan).unwrap();
    let wire = window_in_component(&mut plan);
    for mask in [u32::MAX, !WINDOWS] {
        let mut host = exact_core_link::dynamic(StyleColumn::Web);
        host.property_mask = (host.property_mask | CONTROLS) & mask;
        let mut sites = Vec::new();
        let gaps = host
            .admit_with_sites(&wire, |site, key| {
                if key == "list.window-slot" {
                    sites.push(site);
                }
            })
            .unwrap()
            .missing;
        assert_eq!(gaps.get("list.window-slot"), Some(&1), "{gaps:?}");
        assert!(
            matches!(sites.as_slice(), [exact_core_plan::AdmissionSite::Node(id)]
            if wire.node(*id).node_type == exact_schema::NodeType::List as u8)
        );
    }
    let error = super::boot(&wire, 1, Default::default(), StyleColumn::Web)
        .err()
        .unwrap();
    assert!(
        error.contains("list.window-slot") && error.contains("eager list"),
        "{error}"
    );
    for error in [
        exact_core_link::emit(&wire).unwrap_err(),
        exact_core_link::admit_ios(&wire, false).err().unwrap(),
    ] {
        assert!(error.contains("eager list"), "{error}");
    }
}

fn share_fill(plan: &mut exact_plan::Plan, fill: exact_plan::ArmsId) -> exact_plan::Plan {
    let mut shared = plan
        .component_use_frames
        .iter()
        .find(|f| f.slot_arm == Some(fill))
        .unwrap()
        .clone();
    let def = plan.component_use(shared.use_id).def;
    let (other, _) = plan
        .component_uses
        .iter()
        .enumerate()
        .find(|(i, u)| u.def == def && *i != shared.use_id.0 as usize)
        .unwrap();
    shared.use_id = exact_plan::ComponentUsesId(other as u32);
    plan.component_use_frames.push(shared);
    exact_plan::Plan::decode(&plan.encode()).unwrap()
}

#[test]
fn display_guard_checks_the_item_from_every_caller_of_a_shared_fill() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    for (second, remaining) in [
        ("        Wrapper()", Some(0)),
        (
            "      for other in [\"b\"] key=other:\n        Wrapper()",
            Some(24),
        ),
        ("      Wrapper()", None),
    ] {
        let source = include_str!("../fixtures/display-length-fill.contract")
            .replace("        Wrapper():\n          view height=8", second);
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        let fill = plan
            .component_use_frames
            .iter()
            .find_map(|f| f.slot_arm)
            .unwrap();
        let wire = share_fill(&mut plan, fill);
        let Some(remaining) = remaining else {
            reject_display(&wire);
            assert!(exact_core_link::emit(&wire).is_err());
            continue;
        };
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = super::boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let button = live.target("apply").unwrap();
        for (turn, y) in [48, remaining, 48].into_iter().enumerate() {
            if turn != 0 {
                live.action(exact_plan::ActionsId(0), &[]).unwrap();
            }
            let scene = live.reader();
            assert_eq!(scene.get(button).unwrap().layout.unwrap().rect.y, y * 64);
        }
    }
}

#[test]
fn display_window_checks_all_callers_of_a_shared_fill() {
    let nested = WINDOW_OUTLET.replace(
        "          children",
        r#"          Wrapper():
            children
          Wrapper()
component Wrapper:
  slot
  view:
    view:
      children"#,
    );
    let mut plan = contract::compile_at_tier(&nested, contract::ComponentTier::Frames).unwrap();
    let outlet = plan
        .component_slots
        .iter()
        .find(|s| plan.str(plan.component_def(s.def).name) == "Panel")
        .unwrap();
    let fill = outlet.arm.unwrap();
    let mut eager = share_fill(&mut plan, fill);
    exact_core_link::emit(&eager).unwrap();
    let wire = window_in_component(&mut eager);
    let gaps = admit(&wire).unwrap().missing;
    assert_eq!(gaps.get("list.window-slot"), Some(&1), "{gaps:?}");
    assert!(exact_core_link::emit(&wire).is_err());
}

#[test]
fn display_window_allows_an_outlet_when_development_renders_the_list_eagerly() {
    use exact_core_plan::StyleColumn;
    let padded = WINDOW_OUTLET
        .replace("virtualized=true", "virtualized=true padding=4")
        .replace(
            "width=160 height=24:",
            "width=160 height=24 testId=`item-${k}`:",
        );
    let mixed = padded.replace("component Panel:", r#"        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24:
          for t in range(1) key=t:
            view height=24
component Panel:"#);
    for source in [padded, mixed] {
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        let wire = window_in_component(&mut plan);
        let host = exact_core_link::development(&wire, StyleColumn::Web, false);
        let gaps = host.admit(&wire).unwrap().missing;
        assert!(gaps.is_empty(), "{gaps:?}");
        let live =
            exact_core_plan::boot_selected(&wire, 1, Default::default(), "/", 0., host).unwrap();
        assert!(live.target("item-99").is_some());
    }
}
