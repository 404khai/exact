#[test]
fn video_controls_do_not_change_playback_or_source_flags() {
    use exact_core::scene_delta::columns::{link, Value};
    use exact_core_plan::vocab::PropId;
    let mut held = None;
    let write = link(|_, _| unreachable!()).write;
    for id in [PropId::Muted, PropId::Playsinline] {
        write(&mut held, id as u16, Some(&Value::Bool(true))).unwrap();
    }
    // Paused by default, muted, inline, bundled source.
    let base = 1 | 4 | 8 | 16;
    for (value, expected) in [(None, base), (Some(true), base | 32), (Some(false), base)] {
        write(
            &mut held,
            PropId::Controls as u16,
            value.map(Value::Bool).as_ref(),
        )
        .unwrap();
        assert_eq!(super::video_flags(held.as_deref().unwrap(), true), expected);
    }
}
