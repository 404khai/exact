use super::*;

const HOLDER: &str = "const windowHeights=new Map();";

fn release(routed: bool, selection: Selection) -> String {
    runtime(
        false,
        (routed, routed),
        routed,
        selection,
        false,
        false,
        false,
        (false, false, false),
    )
    .unwrap()
}

fn selection(measured: bool) -> Selection {
    Selection {
        element: true,
        estimated: measured,
        proven: !measured,
        ..Selection::default()
    }
}

fn has_holder(source: &str, selected: bool) -> bool {
    source.contains(HOLDER) == selected
}

#[test]
fn seeded_button_geometry_preserves_only_proven_windows() {
    for (button, admitted) in [
        (r#"appearance="none" display="block" height=36"#, true),
        (
            r#"appearance="none" display="block" height=36 padding=4"#,
            false,
        ),
        (
            r#"appearance="none" display="block" height=36 max-height=64"#,
            false,
        ),
        (r#"appearance="none" display="block""#, false),
        (r#"appearance="auto" height=36"#, false),
        (r#"appearance="none" height=36"#, false),
    ] {
        let source = format!(
            r#"component App
  state current = 0
  action select(i: number)
    current = i
  view
    list virtualized=true height=360 estimated-item-height=36
      for i in range(200) key=i
        button {button} press=select(i)
          text i.toString()
"#
        );
        let compiled = contract::compile(&source).unwrap();
        let plan = Plan::new(&compiled);
        let window = windows(&plan).values().next();
        assert_eq!(window.is_some(), admitted, "{button}");
        if let Some(window) = window {
            assert!(window.pins && !window.measured);
            assert_eq!(window.pitch, 36.);
        }
    }
}

#[test]
fn kept_ports_follows_the_published_measured_lists() {
    let fixture = include_str!("../../../apps/web-fixture/list-window/app.contract");
    let measured = fixture.replace("row height=96", "row height=(position == 0 ? 100 : 96)");
    let element = measured.replace("max-height=\"none\"", "height=480 overflow-y=\"auto\"");
    let list = element.find("          list virtualized=").unwrap();
    let pruned = format!(
        "{}          if false\n{}          else\n            view\n",
        &element[..list],
        element[list..]
            .lines()
            .map(|line| format!("  {line}\n"))
            .collect::<String>()
    );
    for (name, source, ports) in [
        ("fixed", fixture, (false, false)),
        ("pruned", &pruned, (false, false)),
        ("element", &element, (true, false)),
        ("document", &measured, (true, true)),
    ] {
        let compiled = contract::compile(source).unwrap();
        let mut plan = Plan::new(&compiled);
        if name == "pruned" {
            let (&site, _) = windows(&plan).first_key_value().unwrap();
            let arm = plan.node(NodesId(site as u32)).arm.unwrap();
            let region = plan.arm(arm).region;
            let other = plan
                .region(region)
                .arms
                .iter()
                .position(|id| id != arm)
                .unwrap();
            plan.facts.route_arms = Some(BTreeMap::from([(region.0, other)]));
        }
        assert_eq!(kept_ports(&plan, false), Some(ports), "{name}");
    }
}

#[test]
fn seeded_short_enclosing_repeat_excludes_measured_window() {
    let compiled = contract::compile(include_str!(
        "../../tests/fixtures/list-window/nested.contract"
    ))
    .unwrap();
    let plan = Plan::new(&compiled);
    assert_eq!(windows(&plan).len(), 1);
    let qualified = |instances| crate::resource::repeat_keys_qualified(&plan, instances, false);
    assert!(qualified(true));
    assert!(!qualified(false));
    assert_eq!(kept_ports(&plan, qualified(true)), Some((true, false)));
    assert_eq!(
        kept_ports(&plan, qualified(false)),
        None,
        "a measured window under a short repeat cannot use the holder"
    );
}

#[test]
fn kept_height_selection_follows_routing_and_estimates() {
    for (routed, list, expected) in [
        (true, selection(true), true),
        (true, selection(false), false),
        (true, Selection::default(), false),
        (false, selection(true), false),
    ] {
        assert!(
            has_holder(&release(routed, list), expected),
            "routed={routed}, measured={}: expected holder={expected}",
            list.estimated
        );
    }
}

#[test]
fn seeded_kept_height_selection_refuses_missing_and_extra_holders() {
    let measured = selection(true);
    assert!(!has_holder(&release(false, measured), true));
    assert!(!has_holder(&release(true, measured), false));
}
