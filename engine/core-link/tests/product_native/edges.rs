use exact_core::layout_seam::Constraints;
use exact_core_plan::StyleColumn;

#[test]
fn open_edge_publishes_inside_and_outside_a_region() {
    let source = include_str!("../fixtures/open-edge.contract");
    let plan = contract::compile(source).unwrap();
    let generated = exact_core_link::emit(&plan).unwrap();
    if let Some(path) = std::env::var_os("EXACT_CORE_LINK_OUTPUT") {
        std::fs::write(
            std::path::Path::new(&path).join("open-edge.expr"),
            &generated,
        )
        .unwrap();
    }
    assert_eq!(generated, include_str!("../fixtures/open-edge.expr"));
    let links = include!("../fixtures/open-edge.expr").in_column(StyleColumn::Ios);
    let mut session = exact_core_plan::boot_selected(
        &plan,
        7,
        Constraints::new(320 * 64, 640 * 64),
        "/",
        0.,
        links,
    )
    .unwrap();
    let ordinal = exact_kernel_style::StyleId::BorderWidthTop as u16;
    for (step, expected) in [0.333_f32, 0.334].into_iter().enumerate() {
        if step != 0 {
            session.action(exact_plan::ActionsId(0), &[]).unwrap();
        }
        for index in [0, 1] {
            let row = session.reader().node_at(index).unwrap();
            assert_eq!(
                row.properties.style_choice(ordinal),
                Some(expected.to_bits())
            );
            assert_eq!(
                session
                    .core()
                    .computed_style(row.id)
                    .unwrap()
                    .painted_border(),
                [expected, 0., 0., 0.]
            );
        }
    }

    // An unrelated open size must leave a closed border on its table of choices.
    let closed = source.replace("width=160", "width=thickness").replace(
        "border-top-width=thickness",
        "border-top-width=(show ? 1 : 0)",
    );
    let closed = exact_core_link::emit(&contract::compile(&closed).unwrap()).unwrap();
    assert!(closed.contains("::bind_border("));
    assert!(!closed.contains("::bind_painted_style("));
}

#[test]
fn open_z_index_links_on_its_own_and_matches_literal_paint() {
    use exact_core_plan::{paint::PaintOp, Declaration};
    use exact_plan::Value;

    let source = r#"component App:
  state items: string[] = []
  action fill:
    items = ["one", "two", "three"]
  view:
    column:
      button "Populate" press=fill
      for item, i in items key=item:
        view position="relative" z-index=(1 - i)
"#;
    let plan = contract::compile(source).unwrap();
    let generated = exact_core_link::emit_appkit(&plan, false, false, true, true).unwrap();
    assert!(generated.contains("dynamic_bound_with"));
    assert!(generated.contains("parse_scalar_open"));
    let binding = &plan
        .bindings
        .iter()
        .find(|b| {
            b.kind == exact_plan::BindingKind::Style
                && b.id == exact_kernel_style::StyleId::ZIndex as u16
        })
        .unwrap();
    for (value, index) in [
        (Value::Number(1.), Some(1)),
        (Value::Number(0.), Some(0)),
        (Value::Number(-1.), Some(-1)),
        (Value::Number(f64::from(i32::MIN)), Some(i32::MIN)),
        (Value::Number(f64::from(i32::MAX)), Some(i32::MAX)),
        (Value::str(" -2 "), Some(-2)),
        (Value::str(" Auto "), None),
    ] {
        let expected = Some(Declaration::Paint(PaintOp::z_index(index)));
        assert_eq!(
            exact_core_link::parse_style(&plan, binding, &value),
            expected
        );
        assert_eq!(
            exact_core_plan::parse_scalar_open(&plan, binding, &value),
            expected
        );
    }
    for value in [
        Value::Number(0.5),
        Value::Number(f64::NAN),
        Value::Number(f64::INFINITY),
        Value::Number(f64::from(i32::MIN) - 1.),
        Value::Number(f64::from(i32::MAX) + 1.),
        Value::str("2px"),
        Value::str("2147483648"),
    ] {
        assert_eq!(
            exact_core_plan::parse_scalar_open(&plan, binding, &value),
            None
        );
    }
}
