use super::{admit, compile, Plan};

#[test]
fn descriptions_between_conditions_need_the_region_link() {
    let source = include_str!("../fixtures/descriptions-between.contract");
    let p = compile(source);
    assert!(admit(&p).unwrap().missing.is_empty());
    assert!(exact_core_plan::needs_conditional_descriptions(&p));
    let outside = compile(&source.replacen("      if shown:\n        view height=12\n", "", 1));
    assert!(!exact_core_plan::needs_conditional_descriptions(&outside));
}

#[test]
fn conditional_description_margins_need_a_fixed_tag_and_known_direction() {
    let source = r#"component App:
  state shown = true
  action toggle:
    shown = !shown
  view:
    view direction="rtl":
      if shown:
        dl:
          dt:
            text "Day"
          dd:
            text "24 h"
"#;
    let missing = |source: &str| admit(&compile(source)).unwrap().missing;
    assert_eq!(missing(source), Default::default());
    let unknown = source.replace(r#""rtl""#, r#"(shown ? "rtl" : "ltr")"#);
    let key = "value.prop.semanticTag.dd";
    assert_eq!(missing(&unknown).get(key), Some(&1));
    let boot = |source: &str| {
        exact_core_link::boot_at_with_facts(
            &compile(source),
            1,
            Default::default(),
            "/",
            0.,
            exact_core_plan::StyleColumn::Web,
            None,
        )
    };
    let error = boot(&unknown)
        .err()
        .expect("host accepted a changing direction");
    assert!(error.contains(key), "{error}");
    let local = unknown.replace("dd:", r#"dd direction="ltr":"#);
    assert_eq!(missing(&local), Default::default());
    boot(&local).unwrap();
    let mut changing =
        compile(&source.replace(r#"text "Day""#, r#"view testId=(shown ? "dl" : "dd")"#));
    use exact_kernel_style::PropId;
    let tag = changing
        .bindings
        .to_mut()
        .iter_mut()
        .find(|b| b.kind == exact_plan::BindingKind::Prop && b.id == PropId::TestId as u16)
        .unwrap();
    tag.id = PropId::SemanticTag as u16;
    for refused in [
        missing(&source.replace("if shown:", "for item in range(2) key=item:")),
        missing(&source.replace(
            r#"view direction="rtl""#,
            r#"list listStyle="none" height=100"#,
        )),
        admit(&Plan::decode(&changing.encode()).unwrap())
            .unwrap()
            .missing,
    ] {
        for tag in ["dl", "dd"] {
            assert_eq!(
                refused.get(&format!("value.prop.semanticTag.{tag}")),
                Some(&1),
                "{refused:?}"
            );
        }
    }
}

#[test]
fn conditional_description_refuses_component_frames_and_option_matches() {
    // The compiler inlines description lists. Seed their tags in a shared body.
    let mut component = compile(
        r#"component App:
  state shown = true
  view:
    view:
      Details(active=shown)
      Details(active=shown)
component Details(active: bool):
  view:
    view:
      if active:
        view testId="dl":
          view:
            text "Day"
          view testId="dd":
            text "24 h"
"#,
    );
    assert_eq!(component.component_defs.len(), 1);
    assert!(component
        .regions
        .iter()
        .any(|r| r.kind == exact_plan::RegionKind::When
            && r.arm
                .is_some_and(|a| component.is_component_region(component.arm(a).region))));
    use exact_kernel_style::PropId;
    for b in component.bindings.to_mut() {
        if b.kind == exact_plan::BindingKind::Prop && b.id == PropId::TestId as u16 {
            b.id = PropId::SemanticTag as u16;
        }
    }
    let component = Plan::decode(&component.encode()).unwrap();
    let matched = compile(
        r#"component App:
  state picked = some(1)
  view:
    view:
      match picked:
        some(day):
          dl:
            dt:
              text "Day"
            dd:
              text "24 h"
        none:
          text "Empty"
"#,
    );
    assert!(matched
        .regions
        .iter()
        .any(|r| r.kind == exact_plan::RegionKind::Match));
    let mut links = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
    links.property_mask |= exact_core_plan::CONTROLS;
    for p in [component, matched] {
        for missing in [admit(&p).unwrap().missing, links.admit(&p).unwrap().missing] {
            for tag in ["dl", "dd"] {
                assert_eq!(
                    missing.get(&format!("value.prop.semanticTag.{tag}")),
                    Some(&1),
                    "{missing:?}"
                );
            }
        }
    }
}

#[test]
fn conditional_description_requires_one_stable_direction_at_the_nearest_site() {
    use exact_kernel_style::{PropId, StyleId};
    use exact_plan::BindingKind;
    let source = r#"component App:
  state shown = true
  view:
    view direction="ltr" testId="rtl" width=200:
      if shown:
        dl:
          dt:
            text "Term" height=16
          dd:
            text "Day" height=16
"#;
    let mut links = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
    links.theme = Some(exact_core_plan::FULL_THEME);
    let mut plan = compile(source);
    assert!(links.admit(&plan).unwrap().missing.is_empty());
    let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
    builder.theme_token("ltr", "", "rtl", 1, &[]);
    let themed = builder.finish().unwrap();
    let other = plan
        .bindings
        .to_mut()
        .iter_mut()
        .find(|b| b.kind == BindingKind::Prop && b.id == PropId::TestId as u16)
        .unwrap();
    other.kind = BindingKind::Style;
    other.id = StyleId::Direction as u16;
    other.written = false;
    let repeated = Plan::decode(&plan.encode()).unwrap();
    for (name, p) in [("repeated", repeated), ("themed", themed)] {
        let gaps = links.admit(&p).unwrap().missing;
        assert_eq!(
            gaps.get("value.prop.semanticTag.dd"),
            Some(&1),
            "{name}: {gaps:?}"
        );
        assert_eq!(gaps.len(), 1);
    }
}
