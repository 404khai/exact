use super::{admit, compile};

#[test]
fn eager_percentage_height_needs_an_exact_block_basis() {
    let missing = |parent: &str, child: &str| {
        let source = format!(
            r#"component App:
  state full = true
  view:
    list listStyle="none" height=48 width=120:
      view {parent}:
        view {child}
"#
        );
        admit(&compile(&source)).unwrap().missing
    };
    let fill = r#"height="100%""#;
    for (height, child) in [
        ("height=64", fill),
        ("height=64", r#"height=(full ? "100%" : "16px")"#),
        (r#"height="40.015625px""#, r#"height="100.0%""#),
        (
            "height=(full ? 64 : 32)",
            r#"height=(full ? "0%" : "100%")"#,
        ),
    ] {
        let gaps = missing(height, child);
        assert!(gaps.is_empty(), "{height} {child}: {gaps:?}");
    }
    for (parent, child) in [
        ("", fill),
        (r#"height="auto""#, r#"height="0%""#),
        (r#"height=64 display="flex""#, fill),
        (r#"height=(full ? "64px" : "auto")"#, fill),
        ("height=64.01", fill),
        ("height=64", r#"height=(full ? "100%" : "16.01px")"#),
        ("height=64 max-height=32", fill),
        (r#"height=64 box-sizing="border-box" padding-top=1"#, fill),
        ("height=64", r#"min-height="100%""#),
        ("height=64", r#"max-height="100%""#),
        ("height=64", r#"position="absolute" height="100%""#),
        ("height=64", r#"height="calc(100% - 1px)""#),
        (
            r#"height="40.015625px""#,
            r#"height=(full ? "100%" : "50%")"#,
        ),
    ] {
        let gaps = missing(parent, child);
        assert_eq!(
            gaps.get("list.row-percentage-height"),
            Some(&1),
            "{parent} {child}: {gaps:?}"
        );
    }
}

#[test]
fn eager_percentage_height_requires_unthemed_values() {
    let plan = compile(
        r#"component App:
  view:
    list listStyle="none" height=48 width=120:
      view display="block" height="40.015625px":
        view position="relative" height="100%"
"#,
    );
    assert!(admit(&plan).unwrap().missing.is_empty());
    let mut links = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
    links.theme = Some(exact_core_plan::FULL_THEME);
    for (name, replacement) in [
        ("100%", "50%"),
        ("40.015625px", "50%"),
        ("block", "flex"),
        ("relative", "absolute"),
    ] {
        let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
        builder.theme_token(name, "", replacement, 1, &[]);
        let shadowed = builder.finish().unwrap();
        let gaps = links.admit(&shadowed).unwrap().missing;
        assert_eq!(
            gaps.get("list.row-percentage-height"),
            Some(&1),
            "{name}: {gaps:?}"
        );
    }
}
