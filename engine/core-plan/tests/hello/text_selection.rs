use super::{admit, compile};

#[test]
fn plain_text_accepts_only_inert_selection_and_outline_literals() {
    for (name, key) in [
        ("outline-style", "outline_style"),
        ("user-select", "user_select"),
    ] {
        let plan = |node: &str, value: &str| {
            compile(&format!(
                "component App:\n  view:\n    {node} {name}=\"{value}\"\n"
            ))
        };
        let label = plan("text \"Hello\"", "none");
        assert_eq!(admit(&label).unwrap().missing, Default::default(), "{name}");
        exact_core_link::admit_ios(&label, false).unwrap();
        for node in [
            "input aria-label=\"Name\"",
            "text \"Hello\" tabindex=0",
            "text \"Hello\" autofocus=true",
        ] {
            let control = plan(node, "none");
            let mac = exact_core_link::DYNAMIC.admit_appkit(&control).unwrap();
            assert_eq!(
                mac.missing.contains_key(&format!("value.style.{key}")),
                name != "outline-style",
                "{node} {name}"
            );
            let missing = admit(&control).unwrap().missing;
            assert_eq!(missing.get(&format!("value.style.{key}")), Some(&1));
        }
    }
    let computed = compile(
        r#"component App:
  state on = true
  view:
    input aria-label="Field" outline-style=(on ? "none" : "solid")
"#,
    );
    let mac = exact_core_link::DYNAMIC.admit_appkit(&computed).unwrap();
    assert_eq!(mac.missing.get("value.style.outline_style"), Some(&1));
    let dynamic = compile(
        r#"component App:
  state on = true
  view:
    text "Hello" user-select=(on ? "none" : "text")
"#,
    );
    assert_eq!(
        admit(&dynamic)
            .unwrap()
            .missing
            .get("value.style.user_select"),
        Some(&1)
    );
    for value in ["text", "all"] {
        let label = compile(&format!(
            "component App:\n  view:\n    text \"Hello\" user-select=\"{value}\"\n"
        ));
        let missing = admit(&label).unwrap().missing;
        assert_eq!(missing.get("value.style.user_select"), Some(&1));
    }
}

#[test]
fn uikit_selects_static_text_and_prose_containers_only() {
    for source in [
        r#"    text "Hello" user-select="text""#,
        "    column user-select=\"text\":\n      text \"One\"\n      text \"Two\"",
        "    column user-select=\"text\":\n      text \"Skip\" user-select=\"none\"\n      text \"Keep\"",
    ] {
        let plan = compile(&format!("component App:\n  view:\n{source}\n"));
        exact_core_link::admit_ios(&plan, false).unwrap();
        assert!(exact_core_plan::uses_text_selection::<{ u32::MAX }>(&plan));
        assert!(!exact_core_plan::uses_text_selection::<0>(&plan));
        let declared: Vec<_> = plan.nodes.iter()
            .filter_map(|node| exact_core_plan::text_selection(&plan, &node))
            .collect();
        assert_eq!(declared, if source.contains("Skip") { vec![true, false] } else { vec![true] });
        for result in [admit(&plan).unwrap(), exact_core_link::DYNAMIC.admit_appkit(&plan).unwrap()] {
            assert!(result.missing.contains_key("value.style.user_select"));
        }
    }
    let plain = compile("component App:\n  view:\n    text \"Hello\" user-select=\"none\"\n");
    assert!(!exact_core_plan::uses_text_selection::<{ u32::MAX }>(
        &plain
    ));
    for body in [
        r#"    text "Hello" user-select="all""#,
        r#"    text "Hello" user-select=(on ? "none" : "text")"#,
        r#"    input aria-label="Field" user-select="text""#,
        r#"    text "Hello" tabindex=0 user-select="text""#,
        "    button press=toggle user-select=\"text\":\n      text \"Press\"",
    ] {
        let plan = compile(&format!("component App:\n  state on = true\n  action toggle():\n    on = !on\n  view:\n{body}\n"));
        assert!(exact_core_link::admit_ios(&plan, false).is_err(), "{body}");
    }
}
