use super::*;

#[test]
fn offset_edits_keep_the_solver_style_and_rollback() {
    use exact_core::{
        layout_seam::{Constraints, LayoutDriver, TextSource},
        SlotId,
    };

    let mut driver = crate::inspectable_driver();
    let id = |slot| SlotId {
        slot,
        generation: 1,
    };
    let (parent, child) = (id(1), id(2));
    let mut root = ComputedStyle::default();
    root.position = 1;
    let mut style = ComputedStyle::default();
    style.position = 2;
    style.width = StyleValue::Length(30 * 64);
    style.height = StyleValue::Length(10 * 64);
    style.insets[0] = StyleValue::Length(0);
    style.insets[3] = StyleValue::Length(0);
    let kind = LayoutKind::Container;
    let port = Constraints {
        width: 200 * 64,
        height: 100 * 64,
    };
    driver.begin();
    driver
        .mount(parent, None, kind, &root, "", Some(port))
        .unwrap();
    driver
        .mount(child, Some(parent), kind, &style, "", None)
        .unwrap();
    driver
        .flush_sync(&TextSource::default(), &mut |_| Ok(()))
        .unwrap();
    while !driver.commit() {}
    let before = driver.state_text();

    for mixed in [false, true] {
        let mut changed = style.clone();
        changed.insets[0] = StyleValue::Length(103);
        changed.insets[3] = StyleValue::Length(-129);
        if mixed {
            changed.width = StyleValue::Length(14 * 64);
        }
        let expected = crate::inspectable_driver()
            .box_style(kind, &changed)
            .unwrap();
        driver.begin();
        driver.set_style(child, &changed).unwrap();
        let (job, key) = driver.solver_box(child).unwrap();
        assert_eq!(job.tree().style(key), &expected);
        assert_eq!(driver.styled_before.is_some(), mixed);
        driver
            .flush_sync(&TextSource::default(), &mut |_| Ok(()))
            .unwrap();
        while driver.rollback().is_none() {}
        assert_eq!(driver.state_text(), before);
    }
}
