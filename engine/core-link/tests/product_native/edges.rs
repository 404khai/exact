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

#[test]
fn root_corners_select_their_own_reader() {
    use exact_core_plan::paint::{PaintOp, PaintValue};
    let plan = |length: &str| {
        contract::compile(&format!(
            "component App:\n  view:\n    view border-radius=\"{length}\"\n"
        ))
        .unwrap()
    };
    for (length, reader) in [("1.5rem", "rem"), ("1.5em", "em"), ("4px", "points")] {
        let links = exact_core_link::emit_appkit(&plan(length), false, false, true, false).unwrap();
        assert!(links.contains(&format!("PaintOp::{reader}(")));
        assert_eq!(links.contains("PaintOp::rem("), reader == "rem");
    }
    for (property, reads_root) in [("opacity", false), ("border-radius", true)] {
        let p = contract::compile(&format!(
            "component App:\n  state n = 0.5\n  action grow:\n    n = n + 0.01\n  view:\n    view {property}=n\n"
        )).unwrap();
        let links = exact_core_link::emit_appkit(&p, false, false, true, false).unwrap();
        let rows: u32 = links
            .split_once("paint::dynamic_bound_with::<")
            .unwrap()
            .1
            .split_once('>')
            .unwrap()
            .0
            .parse()
            .unwrap();
        assert_eq!(rows & exact_core_plan::ROOT_FONT != 0, reads_root);
    }
    for n in [-1., f32::NAN, f32::INFINITY, f32::MAX] {
        assert!(PaintOp::rem(0, n).is_none());
    }
    let p = plan("0.5rem");
    let radius = p
        .bindings
        .iter()
        .find(|b| b.kind == exact_plan::BindingKind::Style && b.written)
        .unwrap();
    let parse =
        |text: &str| exact_core_plan::parse_scalar_open(&p, &radius, &exact_plan::Value::str(text));
    let Some(exact_core_plan::Declaration::Paint(op)) = parse("0.5rem") else {
        panic!("open radius")
    };
    assert_eq!(op.value, PaintValue::Rem(0.5f32.to_bits()));
    assert_eq!(parse(" .5REM "), parse("0.5rem"));
    assert_eq!(parse("1.0000000596046448rem"), parse("1rem"));
    for invalid in ["-1rem", "1vh", "NaNrem", "1e39rem", "1.rem", "1 rem"] {
        assert!(parse(invalid).is_none());
    }
}

#[test]
fn root_paint_subscriptions_follow_a_design_replacement() {
    use exact_core::style_ir::BodyFont;
    let mut p = contract::compile(
        "component App:\n  view:\n    view font-size=10 width=80 height=60 border-radius=\"8px\"\n",
    )
    .unwrap();
    let word = p.strings.iter().position(|s| s == "8px").unwrap();
    p.strings.set(word, "box.radius");
    let mut builder = exact_plan::builder::PlanBuilder::from_plan(p);
    let token = builder.theme_token("box.radius", "", "8px", 1, &[]);
    let p = builder.finish().unwrap();
    let space = Constraints::new(320 * 64, 640 * 64);
    let mut s = exact_core_link::boot(p.clone(), 1, space, StyleColumn::Web).unwrap();
    let root = s.reader().node_at(0).unwrap().id;
    for (value, body, radius) in [("0.5rem", 22., 11.), ("8px", 18., 8.)] {
        let mut next = p.clone();
        next.strings
            .set(p.theme[token.0 as usize].value.0 as usize, value);
        s.replace_design_plan(
            exact_core_plan::PlanRef::new(next),
            exact_core_link::dynamic(StyleColumn::Web),
            &[root],
        )
        .unwrap();
        let before = s.reader().epoch();
        s.resize_session(&[root], space, BodyFont::from_points(body).unwrap())
            .unwrap();
        assert_eq!(s.reader().epoch() != before, value == "0.5rem");
        let row = s.reader().node_at(0).unwrap();
        let paint = s.style_reader().paint(0, &row, [80., 60.]).unwrap();
        assert_eq!(paint.corners, [[radius; 2]; 4]);
    }
}
