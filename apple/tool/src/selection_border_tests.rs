use super::*;

#[test]
fn physical_hairline_selects_the_uikit_grid_only_with_border_widths() {
    for (row, selected) in [
        ("hr", true),
        (
            r#"view border-top-width="-exact-hairline" border-top-style="solid""#,
            true,
        ),
        (
            r#"view border-right-width=n border-right-style="solid""#,
            true,
        ),
        (
            r#"view border-bottom-width=0.5 border-bottom-style="solid""#,
            true,
        ),
        (
            r#"view border-left-width=1 border-left-style="solid""#,
            true,
        ),
        (r#"view padding-top=0.5"#, false),
    ] {
        let plan = contract::compile(&format!(
            "component App\n  state n = 1\n  view\n    column\n      {row}\n"
        ))
        .unwrap();
        let (header, swift) = swift(&plan.encode()).unwrap();
        assert_eq!(
            header.contains("exact_links_border_grid("),
            selected,
            "{row}"
        );
        assert_eq!(
            swift.contains("exact_links_border_grid(links,"),
            selected,
            "{row}"
        );
        assert_eq!(swift.contains("displayScale"), selected, "{row}");
    }
}
