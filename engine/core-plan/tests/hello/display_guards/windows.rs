use super::{admit, reject_display};
use exact_core_link::boot;

fn window_in_component(plan: &mut exact_plan::Plan) -> exact_plan::Plan {
    // The compiler inlines components containing a list. Give the retained
    // component the inactive list's window policy on the wire.
    let owner = plan.component_def(plan.component_uses[0].def).arm;
    let body = plan
        .nodes
        .iter()
        .position(|n| n.arm == Some(owner) && n.parent.is_none())
        .unwrap();
    install_window(plan, body)
}

fn window_in_branch(plan: &mut exact_plan::Plan) -> exact_plan::Plan {
    let port = plan
        .regions
        .iter()
        .find(|r| {
            r.kind == exact_plan::RegionKind::Each
                && r.arm.is_some()
                && r.parent
                    .is_some_and(|n| plan.node(n).node_type != exact_schema::NodeType::List as u8)
        })
        .unwrap()
        .parent
        .unwrap();
    install_window(plan, port.0 as usize)
}

fn install_window(plan: &mut exact_plan::Plan, body: usize) -> exact_plan::Plan {
    let nodes = plan.nodes.to_mut();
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

fn with_tab_panel(source: &str) -> String {
    source.replacen(
        "    column:",
        r#"    column navigationKey="none" navigationBack="back" position="relative":
      column position="static" role="tabpanel" id="panel" height=0:
        view height=0"#,
        1,
    )
}

fn check_call_frames(mut plan: exact_plan::Plan) {
    use exact_plan::{ComponentUsesId, Plan};

    let call = plan.component_uses[1].clone();
    let mut frame = plan.component_use_frames[0].clone();
    frame.slot_arm = None;
    // Each call captures the prop, with its frame stored in reverse order.
    for i in 1..64 {
        if i > 1 {
            let mut other = call.clone();
            other.order = i + 1;
            plan.component_uses.push(other);
        }
        frame.use_id = ComponentUsesId(i);
        plan.component_use_frames.push(frame.clone());
    }
    plan.component_use_frames.reverse();
    exact_core_link::emit(&Plan::decode(&plan.encode()).unwrap()).unwrap();
    plan.component_use_frames.remove(17);
    let mixed = Plan::decode(&plan.encode()).unwrap();
    reject_display(&mixed);
    assert!(exact_core_link::emit(&mixed).is_err());
}

#[test]
fn a_stateless_branch_preserves_the_captured_label_of_its_window() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let source = r#"component App:
  state word = "old"
  state extra = false
  action edit:
    word = "new"
  view:
    column:
      Panel(query=word):
        view height=8
      if extra:
        Panel(query="")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(query: string):
  slot
  view:
    column:
      children
      if query.length > 0:
        view:
          for k in range(100) key=k:
            text query height=24 display=(query.length > 0 ? "flex" : "none") testId=`label-${k}`
"#;
    let tabbed = with_tab_panel(source);
    for (source, panels) in [(source, 0), (tabbed.as_str(), 1)] {
        let mut plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(exact_core_plan::tab_panels(&plan), panels);
        assert!(plan.slots.iter().all(|s| s.owner.is_none()));
        assert!(plan.nodes.iter().all(|n| n.handlers.is_empty()));
        let fills: Vec<_> = plan
            .component_use_frames
            .iter()
            .filter(|f| f.slot_arm.is_some())
            .map(|f| plan.component_use(f.use_id).arm)
            .collect();
        assert_eq!(fills, [None]);
        assert_eq!(plan.component_uses.len(), 2);
        assert!(plan
            .component_uses
            .iter()
            .all(|u| plan.def_frame(u.def).is_some()));
        let wire = window_in_branch(&mut plan);
        // Removing the definition frame leaves only the call with children framed.
        plan.component_def_frames.clear();
        let mixed = exact_plan::Plan::decode(&plan.encode()).unwrap();
        reject_display(&mixed);
        assert!(exact_core_link::emit(&mixed).is_err());
        check_call_frames(mixed);
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let first = live.target("label-0").unwrap();
        assert!(live.target("label-99").is_none());
        let scene = live.reader();
        let label = scene.get(first).unwrap();
        assert_eq!(label.text, "old");
        assert_eq!(label.layout.unwrap().rect.height, 24 * 64);
        live.action(ActionsId(0), &[]).unwrap();
        assert_eq!(
            live.reader().get(first).unwrap().text,
            "new",
            "{panels} panels"
        );
        while let Some(revision) = live.take_revision() {
            live.acknowledge(revision.epoch).unwrap();
        }
        live.report_window(live.target("port").unwrap(), 2400.)
            .unwrap();
        let last = live.target("label-99").unwrap();
        let scene = live.reader();
        let label = scene.get(last).unwrap();
        assert_eq!(label.text, "new");
        assert_eq!(label.layout.unwrap().rect.height, 24 * 64);
    }
}

#[test]
fn window_fill_uses_the_latest_captured_argument_on_edit_and_scroll() {
    let [small, large] = [100, 10_000].map(edit_window_label);
    if cfg!(debug_assertions) {
        // Key comparisons include reconciliation of the mounted scene.
        assert!(
            large <= small,
            "key comparisons grew from {small} to {large}"
        );
    }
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
    boot(&wire, 1, space, StyleColumn::Web).unwrap()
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
    let before = live.core().table_work().read();
    live.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert_ne!(live.target("label-0").unwrap(), first);
    if cfg!(debug_assertions) {
        let after = live.core().table_work().read();
        assert!(after.keys_compared > before.keys_compared);
        assert!(after.rows_visited > before.rows_visited);
    }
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
    if cfg!(debug_assertions) {
        let rendered = live.core().table_work().read().rows_rendered - before;
        assert!(
            rendered <= 2,
            "{rendered} nodes rendered for a status change"
        );
    }
    let before = live.core().table_work().read();
    live.action(exact_plan::ActionsId(0), &[]).unwrap();
    let after = live.core().table_work().read();
    if cfg!(debug_assertions) {
        assert_eq!(after.rows_visited, before.rows_visited);
    }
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
    after.keys_compared - before.keys_compared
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
    let tabbed = with_tab_panel(source);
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
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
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
fn window_reads_a_prop_captured_from_a_lazy_caller() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::Plan;

    let source = r#"component App:
  state extra = false
  view:
    column:
      Outer(query="hello")
      if extra:
        Outer(query="")
        Panel(query="")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Outer(query: string):
  view:
    column:
      Panel(query=query)
component Panel(query: string):
  state word = "hi"
  view:
    view:
      for k in range(100) key=k:
        view height=24:
          view height=12 testId=`guard-${k}` display=(query.length > 0 ? "flex" : "none")
"#;
    for source in [source, &with_tab_panel(source)] {
        let mut plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        let outer = plan
            .component_uses
            .iter()
            .find(|u| u.arm.is_none())
            .unwrap()
            .def;
        assert_eq!(plan.str(plan.component_def(outer).name), "Outer");
        assert_eq!(plan.component_defs.len(), 2);
        plan.component_def_frames.retain(|f| f.def != outer);
        plan.component_use_frames
            .retain(|f| plan.component_uses[f.use_id.0 as usize].def != outer);
        let mut wire = window_in_branch(&mut plan);
        assert_eq!(wire.component_def_frames.len(), 1);
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
        assert!(live.target("guard-99").is_none());
        while let Some(revision) = live.take_revision() {
            live.acknowledge(revision.epoch).unwrap();
        }
        live.report_window(live.target("port").unwrap(), 2400.)
            .unwrap();
        let last = live.target("guard-99").unwrap();
        let scene = live.reader();
        assert_eq!(
            scene.get(last).unwrap().layout.unwrap().rect.height,
            12 * 64
        );
        // Capture only the outer prop. The row still needs Panel's own value.
        wire.component_def_frames[0].def = outer;
        wire.component_def_frames[0].slots.len = 0;
        let lazy = Plan::decode(&wire.encode()).unwrap();
        reject_display(&lazy);
        assert!(exact_core_link::emit(&lazy).is_err());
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
                let mut live = boot(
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
    boot(&plan, 1, Default::default(), StyleColumn::Web).unwrap();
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
    let error = boot(&wire, 1, Default::default(), StyleColumn::Web)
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
        let source = include_str!("../../fixtures/display-length-fill.contract")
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
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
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
fn display_shared_fill_width_is_independent_of_caller_depth() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::{ComponentUsesId, Plan, MAX_SITE_DEPTH};

    for count in [MAX_SITE_DEPTH, MAX_SITE_DEPTH + 1] {
        let loops = "      for other in [\"b\"] key=other:\n        Wrapper()\n".repeat(count - 1);
        let source = include_str!("../../fixtures/display-length-fill.contract")
            .replace("        Wrapper():\n          view height=8\n", &loops);
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_uses.len(), count);
        assert_eq!(plan.component_use_frames.len(), 1);
        let frame = plan.component_use_frames[0].clone();
        for i in 1..count {
            let mut use_frame = frame.clone();
            use_frame.use_id = ComponentUsesId(i as u32);
            plan.component_use_frames.push(use_frame);
        }
        let mut wire = Plan::decode(&plan.encode()).unwrap();
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let button = live.target("apply").unwrap();
        assert_eq!(
            live.reader().get(button).unwrap().layout.unwrap().rect.y,
            count as i32 * 24 * 64
        );

        let root = wire
            .regions
            .iter()
            .find(|r| r.kind == exact_plan::RegionKind::Each)
            .unwrap()
            .parent;
        let outside = wire.component_uses.last_mut().unwrap();
        outside.parent = root;
        outside.arm = None;
        outside.order = (count + 1) as u32;
        let invalid = Plan::decode(&wire.encode()).unwrap();
        reject_display(&invalid);
        assert!(exact_core_link::emit(&invalid).is_err());
    }
}

#[test]
fn display_guard_refuses_a_shared_fill_that_calls_itself() {
    let source = include_str!("../../fixtures/display-length-fill.contract").replace(
        "        Wrapper():\n          view height=8",
        "        Wrapper()",
    );
    let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
    let fill = plan.component_use_frames[0].slot_arm.unwrap();
    let mut wire = share_fill(&mut plan, fill);
    // Only the second caller supplies a loop item. The first enters the same fill again.
    wire.component_uses[0].parent = None;
    wire.component_uses[0].arm = Some(fill);
    wire.component_uses[0].order = 1;
    let invalid = exact_plan::Plan::decode(&wire.encode()).unwrap();
    reject_display(&invalid);
    assert!(exact_core_link::emit(&invalid).is_err());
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

#[test]
fn window_in_an_argument_free_component_keeps_an_unread_outer_item() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let source = r#"component App:
  state word = "old"
  state extra = false
  action edit:
    word = "new"
  view:
    column:
      for group, i in [word] key=i:
        text group testId="group"
        Panel()
      if extra:
        Panel()
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel:
  view:
    view:
      for k in range(100) key=k:
        text `row-${k}` height=24 testId=`label-${k}`
"#;
    let dormant = source.replace(
        "      if extra:\n        Panel()",
        "      if extra:\n        Panel()\n        Wrapper():\n          view height=8\n        Wrapper()",
    ) + "component Wrapper:\n  slot\n  view:\n    view:\n      children\n";
    for (size, reads_outer, source, slots) in [
        (100, true, source, 0),
        (100, false, source, 0),
        (10_000, false, source, 0),
        (100, false, dormant.as_str(), 1),
    ] {
        let source = source.replace("range(100)", &format!("range({size})"));
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_slots.len(), slots);
        let mut wire = window_in_component(&mut plan);
        if reads_outer {
            // A decoded text binding can read past the row and the component carrier.
            let row = wire
                .regions
                .iter()
                .find(|r| {
                    r.parent.is_some_and(|id| {
                        wire.node(id).node_type == exact_schema::NodeType::List as u8
                    })
                })
                .unwrap()
                .arms
                .iter()
                .next();
            let b = wire
                .nodes
                .iter()
                .find(|n| n.arm == row)
                .unwrap()
                .bindings
                .iter()
                .find(|id| {
                    wire.binding(*id).kind == exact_plan::BindingKind::Prop
                        && wire.binding(*id).id == exact_kernel_style::PropId::Text as u16
                })
                .unwrap();
            let mut body = exact_plan::asm::Asm::new();
            body.load_item(2);
            let mut builder = exact_plan::builder::PlanBuilder::from_plan(wire);
            let code = builder.code(body);
            wire = builder.finish().unwrap();
            wire.bindings.to_mut()[b.0 as usize].expr = code;
            wire = exact_plan::Plan::decode(&wire.encode()).unwrap();
        }
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let first = live.target("label-0").unwrap();
        assert!(live.target("label-99").is_none());
        let original = if reads_outer { "old" } else { "row-0" };
        assert_eq!(live.reader().get(first).unwrap().text, original);
        let before = live.core().table_work().read();
        live.action(ActionsId(0), &[]).unwrap();
        let after = live.core().table_work().read();
        assert_eq!(
            live.reader()
                .get(live.target("group").unwrap())
                .unwrap()
                .text,
            "new"
        );
        assert_eq!(live.target("label-0"), Some(first));
        let edited = if reads_outer { "new" } else { "row-0" };
        assert_eq!(live.reader().get(first).unwrap().text, edited);
        if cfg!(debug_assertions) {
            assert_eq!(after.rows_visited, before.rows_visited);
            if !reads_outer {
                let rendered = after.rows_rendered - before.rows_rendered;
                assert!(
                    rendered <= 2,
                    "{rendered} nodes rendered for an unread outer item"
                );
                // Only the group label and the port need key comparisons.
                assert!(after.keys_compared - before.keys_compared <= 6);
            }
        }
        while let Some(rev) = live.take_revision() {
            live.acknowledge(rev.epoch).unwrap();
        }
        live.report_window(live.target("port").unwrap(), 2400.)
            .unwrap();
        let last = live.target("label-99").unwrap();
        let text = if reads_outer { "new" } else { "row-99" };
        assert_eq!(live.reader().get(last).unwrap().text, text);
    }
}

#[test]
fn window_item_dependencies_survive_outer_edits() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let source = r#"component App:
  state word = "old"
  action edit:
    word = "new"
  view:
    column:
      for group, index in [word] key=index:
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for k in range(100) key=k:
            text (k == 99 ? group : "fixed") height=24 testId=`label-${k}`
"#;
    let space = Constraints::new(320 * 64, 640 * 64);
    let run = |source: &str, starts_with_one| {
        let plan = contract::compile(source).unwrap();
        let mut live = boot(&plan, 1, space, StyleColumn::Web).unwrap();
        let first = live.target("label-0").unwrap();
        assert_eq!(live.target("label-1").is_none(), starts_with_one);
        live.action(ActionsId(0), &[]).unwrap();
        assert!(live.target("label-1").is_some());
        (live, first)
    };
    let filled = source.replace(
        "            text (k == 99 ? group : \"fixed\") height=24 testId=`label-${k}`",
        "            view height=24:\n              Wrapper():\n                text group testId=`label-${k}`\n              Wrapper()",
    ) + "component Wrapper:\n  slot\n  view:\n    view:\n      children\n";
    let tabbed = with_tab_panel(&filled);
    for source in [&filled, &tabbed] {
        let plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_slots.len(), 1);
        let mut live = boot(&plan, 1, space, StyleColumn::Web).unwrap();
        let label = live.target("label-0").unwrap();
        assert_eq!(live.reader().get(label).unwrap().text, "old");
        live.action(ActionsId(0), &[]).unwrap();
        assert_eq!(live.reader().get(label).unwrap().text, "new");
    }

    let subject = source.replace("range(100)", r#"(group == "old" ? [0] : [0, 1])"#);
    let (live, first) = run(&subject, true);
    assert_eq!(live.target("label-0"), Some(first));
    let (live, first) = run(&source.replace("key=k", "key=`${group}-${k}`"), false);
    assert_ne!(live.target("label-0").unwrap(), first);

    let (mut live, first) = run(source, false);
    assert_eq!(live.target("label-0"), Some(first));
    assert!(live.target("label-99").is_none());
    while let Some(r) = live.take_revision() {
        live.acknowledge(r.epoch).unwrap();
    }
    live.report_window(live.target("port").unwrap(), 2400.)
        .unwrap();
    let last = live.target("label-99").unwrap();
    assert_eq!(live.reader().get(last).unwrap().text, "new");
}

const LAZY_PANEL: &str = r#"component App:
  state word = "old"
  state extra = false
  state note = "a"
  action edit:
    word = "new"
  action touch:
    note = "b"
  view:
    column:
      text note testId="note"
      Panel(query=word)
      if extra:
        Panel(query="")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(query: string):
  view:
    column:
      if query.length > 0:
        view:
          for k in (query == "old" ? [0] : [0, 1]) key=k:
            text `item-${k}` height=24 testId=`label-${k}`
"#;

#[test]
fn a_window_rechecks_its_lazy_argument_with_and_without_an_earlier_read() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let run = |condition: &str, rekey: bool| {
        let mut source = LAZY_PANEL.replace("if query.length > 0:", &format!("if {condition}:"));
        if rekey {
            source = source.replace(
                r#"(query == "old" ? [0] : [0, 1]) key=k"#,
                "[0] key=`${query}-${k}`",
            );
        }
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_defs.len(), 1);
        assert_eq!(plan.component_defs[0].props.len, 1);
        assert!(plan.component_use_frames.is_empty() && plan.component_def_frames.is_empty());
        let wire = window_in_branch(&mut plan);
        exact_core_link::emit(&wire).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
        let first = live.target("label-0").unwrap();
        assert!(live.target("label-1").is_none());
        live.action(ActionsId(0), &[]).unwrap();
        assert_eq!(
            live.target("label-0").unwrap() != first,
            rekey,
            "{condition}"
        );
        assert_eq!(live.target("label-1").is_none(), rekey, "{condition}");
    };
    for condition in ["query.length > 0", "true"] {
        run(condition, false);
        run(condition, true);
    }
}

#[test]
fn a_window_can_start_reading_a_lazy_argument_after_an_edit() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::{ActionsId, Opcode, RegionKind};

    let source = LAZY_PANEL
        .replace("if query.length > 0:", "if true:")
        .replace(
            "component Panel(query: string):",
            "component Panel(query: string):\n  derive visible = query == \"new\"",
        );
    for (expression, rekey) in [
        (
            r#"(query == "old" ? [0] : (visible ? [0, 1] : [0])) key=k"#,
            false,
        ),
        (r#"[0] key=(query == "old" ? "before" : query)"#, true),
    ] {
        let source = source.replace(r#"(query == "old" ? [0] : [0, 1]) key=k"#, expression);
        let tabbed = with_tab_panel(&source);
        for source in [&source, &tabbed] {
            let mut plan =
                contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
            assert!(plan.component_use_frames.is_empty() && plan.component_def_frames.is_empty());
            // Only the window reads the root slot. Its other branch needs the lazy prop.
            let region = plan
                .regions
                .iter()
                .find(|r| {
                    r.kind == RegionKind::Each
                        && plan.code(if rekey { r.key } else { r.subject })[0]
                            == Opcode::LoadDerive as u8
                })
                .unwrap();
            let start = if rekey { region.key } else { region.subject }.offset as usize;
            if !rekey {
                // Evaluate the derive in the branch's own replayable frame.
                let i = plan
                    .derives
                    .iter()
                    .position(|d| plan.str(d.name).ends_with("visible"))
                    .unwrap();
                plan.derives[i].owner = region.arm;
            }
            plan.code.to_mut()[start..start + 5].copy_from_slice(&[
                Opcode::LoadSlot as u8,
                0,
                0,
                0,
                0,
            ]);
            let wire = window_in_branch(&mut plan);
            exact_core_link::emit(&wire).unwrap();
            let space = Constraints::new(320 * 64, 640 * 64);
            let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
            let first = live.target("label-0").unwrap();
            assert!(live.target("label-1").is_none());
            // The intervening render keeps the window without rechecking membership.
            live.action(ActionsId(1), &[]).unwrap();
            assert_eq!(
                live.reader()
                    .get(live.target("note").unwrap())
                    .unwrap()
                    .text,
                "b"
            );
            assert_eq!(live.target("label-0"), Some(first));
            live.action(ActionsId(0), &[]).unwrap();
            assert_eq!(live.target("label-0").unwrap() != first, rekey);
            assert_eq!(live.target("label-1").is_none(), rekey);
        }
    }
}

const LOCAL_PANEL: &str = r#"component App:
  state extra = false
  view:
    column:
      Parent()
      if extra:
        Parent()
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Parent:
  state items = ["a", "b"]
  state dormant = false
  action grow:
    items = ["a", "b", "c"]
  view:
    column:
      button "Grow" press=grow testId="grow"
      Child(values=items)
      if dormant:
        Child(values=["d"])
component Child(values: string[]):
  view:
    view:
      for value in values key=value:
        text value height=24 testId=`row-${value}`
"#;

#[test]
fn a_window_rechecks_a_lazy_argument_after_a_local_edit() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::EventKind;

    let mut plan = contract::compile_at_tier(LOCAL_PANEL, contract::ComponentTier::Frames).unwrap();
    assert_eq!(plan.component_defs.len(), 2);
    assert_eq!(plan.component_def_frames.len(), 1);
    let child = plan
        .component_uses
        .iter()
        .find(|u| plan.str(plan.component_def(u.def).name) == "Child")
        .unwrap();
    assert!(plan.def_frame(child.def).is_none());
    assert!(plan.component_use_frames.is_empty());
    let wire = window_in_branch(&mut plan);
    exact_core_link::emit(&wire).unwrap();
    let space = Constraints::new(320 * 64, 640 * 64);
    let mut live = boot(&wire, 1, space, StyleColumn::Web).unwrap();
    let first = live.target("row-a").unwrap();
    assert!(live.target("row-c").is_none());
    let grow = live.target("grow").unwrap();
    live.dispatch(grow, EventKind::Press, None).unwrap();
    assert_eq!(live.target("row-a"), Some(first));
    let added = live
        .target("row-c")
        .expect("The third row should appear after Grow");
    while let Some(revision) = live.take_revision() {
        live.acknowledge(revision.epoch).unwrap();
    }
    live.report_window(live.target("port").unwrap(), 96.)
        .unwrap();
    assert_eq!(live.target("row-c"), Some(added));
}

#[test]
fn window_row_using_a_lazy_argument_observes_the_outer_item() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let source = r#"component App:
  state word = "old"
  state extra = false
  action edit:
    word = "new"
  view:
    column:
      for group, i in [word] key=i:
        text group testId="group"
        Panel(label=group)
      if extra:
        Panel(label="other")
        list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="port":
          for t in range(1) key=t:
            view height=24
component Panel(label: string):
  view:
    view:
      for k in range(4) key=k:
        text label height=24 testId=`label-${k}`
"#;
    let tabbed = with_tab_panel(source);
    for (source, fixed) in [
        (source, false),
        (source, true),
        (tabbed.as_str(), false),
        (tabbed.as_str(), true),
    ] {
        let source = if fixed {
            source.replace("label=group", r#"label="fixed""#)
        } else {
            source.to_owned()
        };
        let mut plan = contract::compile_at_tier(&source, contract::ComponentTier::Frames).unwrap();
        assert!(plan.component_def_frames.is_empty() && plan.component_use_frames.is_empty());
        assert_eq!(plan.component_defs[0].props.len, 1);
        let plan = window_in_component(&mut plan);
        exact_core_link::emit(&plan).unwrap();
        let space = Constraints::new(320 * 64, 640 * 64);
        let mut live = boot(&plan, 1, space, StyleColumn::Web).unwrap();
        let first = live.target("label-0").unwrap();
        let text = if fixed { "fixed" } else { "old" };
        assert_eq!(live.reader().get(first).unwrap().text, text);
        let before = live.core().table_work().read();
        live.action(ActionsId(0), &[]).unwrap();
        let after = live.core().table_work().read();
        let rendered = after.rows_rendered - before.rows_rendered;
        assert_eq!(
            live.reader()
                .get(live.target("group").unwrap())
                .unwrap()
                .text,
            "new"
        );
        let edited = if fixed { "fixed" } else { "new" };
        assert_eq!(live.reader().get(first).unwrap().text, edited);
        if cfg!(debug_assertions) {
            if fixed {
                // The group label, the port and the optional panel belong to the outer render.
                let outer = 2 + exact_core_plan::tab_panels(&plan) as u64;
                assert!(
                    rendered <= outer,
                    "{rendered} nodes rendered for a literal argument"
                );
            }
            assert_eq!(after.rows_visited, before.rows_visited);
        }
    }
}

fn lazy_labels(count: usize) -> String {
    LAZY_PANEL
        .replace(r#"text note testId="note""#, "view height=1")
        .replace(
            r#"(query == "old" ? [0] : [0, 1])"#,
            &format!("range({count})"),
        )
        .replace("text `item-${k}`", "text query")
        .replace("if query.length > 0:", "if true:")
        .replace(
            "Panel(query=word)",
            r#"Panel(query=(word == "old" ? word : note))"#,
        )
}

fn read_word_before_the_argument(plan: &mut exact_plan::Plan) {
    use exact_plan::{BindingKind, Opcode};
    // The condition reads the root slot. Only its second branch needs the live call.
    let text = plan
        .bindings
        .iter()
        .find(|b| b.kind == BindingKind::Prop && b.id == exact_kernel_style::PropId::Text as u16)
        .unwrap();
    let load = exact_plan::bytecode::instructions(plan.code(text.expr))
        .map(Result::unwrap)
        .find(|step| step.op == Opcode::LoadDerive)
        .unwrap();
    let start = text.expr.offset as usize + load.pc;
    plan.code.to_mut()[start..start + 5].copy_from_slice(&[Opcode::LoadSlot as u8, 0, 0, 0, 0]);
}

#[test]
fn window_rows_follow_a_lazy_argument_across_cache_hits_and_new_reads() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let rows = lazy_labels(4);
    // An earlier binding can populate the argument cache before the first row.
    let header = rows.replace("if true:", "text query\n      if true:");
    let sibling = rows.replace("view height=1", "text word");
    let delayed = rows.replace("text query", r#"text (query == "old" ? "old" : query)"#);
    for (source, first_read) in [
        (&header, false),
        (&sibling, false),
        (&rows, false),
        (&delayed, true),
    ] {
        for source in [source, &with_tab_panel(source)] {
            let mut plan =
                contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
            assert!(plan.component_use_frames.is_empty() && plan.component_def_frames.is_empty());
            if first_read {
                read_word_before_the_argument(&mut plan);
            }
            let wire = window_in_branch(&mut plan);
            exact_core_link::emit(&wire).unwrap();
            let mut live = boot(
                &wire,
                1,
                Constraints::new(320 * 64, 640 * 64),
                StyleColumn::Web,
            )
            .unwrap();
            let ids = ["label-0", "label-1", "label-2", "label-3"];
            let nodes = ids.map(|id| live.target(id).unwrap());
            for (action, expected) in [(None, "old"), (Some(0), "a"), (Some(1), "b")] {
                let before = live.core().table_work().read();
                if let Some(id) = action {
                    live.action(ActionsId(id), &[]).unwrap();
                }
                for (id, node) in ids.into_iter().zip(nodes) {
                    assert_eq!(live.target(id), Some(node));
                    assert_eq!(live.reader().get(node).unwrap().text, expected, "{id}");
                }
                if cfg!(debug_assertions) {
                    assert_eq!(
                        live.core().table_work().read().rows_visited,
                        before.rows_visited
                    );
                }
            }
        }
    }
}

#[test]
fn a_row_first_mounted_by_scroll_can_start_reading_a_lazy_argument() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::ActionsId;

    let source = lazy_labels(100).replace(
        "text query",
        r#"text (k == 99 ? (query == "old" ? "old" : query) : "other")"#,
    );
    let (app, _) = source.split_once("component Panel").unwrap();
    let keyed = source.replacen(
        app,
        &app.replace("\n      ", "\n        ").replace(
            "    column:\n",
            "    column:\n      for group in [0] key=group:\n",
        ),
        1,
    );
    for source in [
        &source,
        &with_tab_panel(&source),
        &keyed,
        &with_tab_panel(&keyed),
    ] {
        let mut plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        assert!(plan.component_use_frames.is_empty() && plan.component_def_frames.is_empty());
        read_word_before_the_argument(&mut plan);
        let wire = window_in_branch(&mut plan);
        exact_core_link::emit(&wire).unwrap();
        let mut live = boot(
            &wire,
            1,
            Constraints::new(320 * 64, 640 * 64),
            StyleColumn::Web,
        )
        .unwrap();
        assert!(live.target("label-99").is_none());
        while let Some(r) = live.take_revision() {
            live.acknowledge(r.epoch).unwrap();
        }
        live.report_window(live.target("port").unwrap(), 2400.)
            .unwrap();
        let last = live.target("label-99").unwrap();
        assert_eq!(live.reader().get(last).unwrap().text, "old");
        for (id, expected) in [(0, "a"), (1, "b")] {
            let before = live.core().table_work().read();
            live.action(ActionsId(id), &[]).unwrap();
            assert_eq!(live.target("label-99"), Some(last));
            assert_eq!(live.reader().get(last).unwrap().text, expected);
            assert_eq!(
                live.core().table_work().read().rows_visited,
                before.rows_visited
            );
        }
    }
}

#[test]
fn window_rows_follow_a_lazy_argument_after_a_local_edit() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::StyleColumn;
    use exact_plan::EventKind;

    let source = LOCAL_PANEL
        .replace(
            "for value in values key=value:",
            "for value in range(4) key=value:",
        )
        .replace(
            "text value height=24",
            r#"text (values.length > 2 ? "new" : "old") height=24"#,
        );
    for source in [&source, &with_tab_panel(&source)] {
        let mut plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
        assert_eq!(plan.component_def_frames.len(), 1);
        assert!(plan.component_use_frames.is_empty());
        let wire = window_in_branch(&mut plan);
        exact_core_link::emit(&wire).unwrap();
        let mut live = boot(
            &wire,
            1,
            Constraints::new(320 * 64, 640 * 64),
            StyleColumn::Web,
        )
        .unwrap();
        let rows = ["row-0", "row-1"].map(|id| live.target(id).unwrap());
        for row in rows {
            assert_eq!(live.reader().get(row).unwrap().text, "old");
        }
        live.dispatch(live.target("grow").unwrap(), EventKind::Press, None)
            .unwrap();
        for row in rows {
            assert_eq!(live.reader().get(row).unwrap().text, "new");
        }
    }
}
