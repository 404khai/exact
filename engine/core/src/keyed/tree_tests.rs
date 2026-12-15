use super::*;

#[test]
fn row_storage_reserves_the_declared_fields_together() {
    let node = Node {
        row: Row {
            key: String::from("a"),
            text: Some(String::from("body")),
            test_id: None,
        },
        declaration: 17,
        kind: LayoutKind::Text,
        fields: Vec::new(),
        children: Vec::new(),
    };
    let (fields, _, _) = scalars(node.clone(), String::as_str);
    assert_eq!(matches_row(&fields, &node, String::as_str), Some(true));
    assert_eq!(fields.capacity(), 7);
}

#[test]
fn borrowed_comparison_rejects_each_changed_child_scalar() {
    let node = Node {
        row: Row {
            key: String::from("a"),
            text: Some(String::from("message")),
            test_id: Some(String::from("row")),
        },
        kind: LayoutKind::Container,
        declaration: 5,
        fields: Vec::new(),
        children: Vec::new(),
    };
    let (fields, _, _) = scalars(node.clone(), String::as_str);
    assert_eq!(matches_row(&fields, &node, String::as_str), Some(true));
    for i in 0..fields.len() {
        let mut changed = fields.clone();
        changed[i] = match &fields[i] {
            Scalar::Utf8(_) => Scalar::Utf8("different".into()),
            Scalar::U32(v) => Scalar::U32(v.wrapping_add(1)),
            Scalar::Bool(v) => Scalar::Bool(!v),
            _ => panic!("unexpected child field"),
        };
        assert_eq!(
            matches_row(&changed, &node, String::as_str),
            (i != 0).then_some(false),
            "field {i}"
        );
    }
    assert_eq!(matches_row(&fields[..6], &node, String::as_str), None);

    let mut empty = node;
    empty.row.test_id = None;
    empty.row.text = None;
    let (fields, _, _) = scalars(empty.clone(), String::as_str);
    assert_eq!(matches_row(&fields, &empty, String::as_str), Some(true));
    empty.row.text = Some(String::new());
    assert_eq!(matches_row(&fields, &empty, String::as_str), Some(false));
    empty.row.text = None;
    empty.row.test_id = Some(String::new());
    assert_eq!(matches_row(&fields, &empty, String::as_str), Some(false));
}

#[test]
fn seeded_bound_field_capacity_excludes_text_and_test_id() {
    use crate::scene_delta::StringProperty;
    for width in [0, 1, 10] {
        let mut fields = vec![
            (Field::Text, 50),
            (Field::String(StringProperty::TestId), 51),
        ];
        fields.extend((0..width).map(|i| (Field::HostStyle(i), i)));
        let nodes = Declarations::new(vec![2], |_| {
            Ok::<_, ()>((LayoutKind::Container, fields.clone()))
        })
        .unwrap()
        .compile(Ok::<_, ()>)
        .unwrap();
        let node = nodes
            .evaluate(2, String::from("k"), |_, &n| Ok::<_, ()>(Some(n)))
            .unwrap();
        assert_eq!((node.row.text, node.row.test_id), (Some(50), Some(51)));
        assert_eq!(node.fields.len(), usize::from(width));
        assert_eq!(node.fields.capacity(), node.fields.len());
        for (i, pair) in node.fields.into_iter().enumerate() {
            assert_eq!(pair, (Field::HostStyle(i as u16), Some(i as u16)));
        }
    }
}
