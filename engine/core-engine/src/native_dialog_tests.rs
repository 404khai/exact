use super::*;

#[test]
fn dialog_rows_follow_published_positions() {
    let numbers = NodeNumbers::default();
    let mut rows = PublishedRows::default();
    let mut tables = exact_scene::Tables::default();
    let mut dialogs = Dialogs::default();
    for node in [7, 4] {
        dialogs.roots.insert(
            node,
            DialogRoot {
                id: None,
                label: None,
                kind: 1,
                commanded: true,
                closes: 0,
                detents: String::new(),
                grabber: 0,
                popover: false,
            },
        );
    }
    for (node, kind, children) in [
        (7, Kind::Box, vec![4, 2, 1]),
        (4, Kind::Box, vec![3]),
        (3, Kind::Text, vec![]),
        (2, Kind::Text, vec![]),
        (1, Kind::Button, vec![]),
    ] {
        rows.insert(numbers.id(node).unwrap(), tables.items.len());
        tables.items.push(exact_scene::Item {
            node: exact_scene::Node::new(node, 0, kind as u32, 0, 0., 0., 0., 0.),
            children,
        });
    }
    insert(&mut tables.sides, exact_scene::Text::new(3), "Inner".into());
    insert(&mut tables.sides, exact_scene::Text::new(2), "Outer".into());
    dialogs
        .publish(
            &mut tables,
            None,
            &numbers,
            &rows,
            &ReaderProjection::default(),
        )
        .unwrap();
    assert_eq!(tables.sides.dialogs[&7].1, "Outer");
    assert_eq!(tables.sides.dialogs[&4].1, "Inner");
    assert_eq!(tables.sides.dialogparts.len(), 3);

    // A splice moved the title. Refuse a stale position pointing at the other dialog.
    let title = numbers.id(2).unwrap();
    rows.place(title, 2);
    assert!(dialogs
        .publish(
            &mut tables,
            None,
            &numbers,
            &rows,
            &ReaderProjection::default()
        )
        .is_err());
    rows.remove(title);
    assert!(dialogs
        .publish(
            &mut tables,
            None,
            &numbers,
            &rows,
            &ReaderProjection::default()
        )
        .is_err());
}
