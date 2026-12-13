use exact_plan::Value;

/// Recheck the mounted branch at action delivery. A queued release can outlive an id or style change.
pub(super) fn height_release_allowed<const DATA: bool, const SELECT: u32>(
    session: &exact_core_plan::Session<DATA, SELECT>,
    handle: exact_core::SlotId,
) -> bool {
    use exact_core::scene_delta::columns::Value;

    let reader = session.reader();
    let Some(row) = reader.get(handle) else {
        return false;
    };
    let columns = row.properties.carried();
    match columns
        .as_ref()
        .and_then(|c| c.get(exact_schema::PropId::HeightDragFor as u16))
    {
        None => true,
        Some(Value::Str(name)) => height_owner(session.core(), &reader, row, name).is_some(),
        _ => false,
    }
}

fn height_owner(
    core: &exact_core::CoreSession,
    reader: &exact_core::scene_delta::ReaderProjection,
    mut row: exact_core::scene_delta::TextNode,
    name: &exact_core::scene_delta::Text,
) -> Option<exact_core::SlotId> {
    use exact_core::scene_delta::StringProperty;
    use exact_core::style_ir::{Display, StyleValue};

    if name.with_str(str::is_empty) {
        return None;
    }
    let handle = row.id;
    let mut owner = None;
    loop {
        let layout = row.layout?;
        if layout.display == Display::None
            || row.properties.flag(exact_schema::PropId::Disabled as u16) == Some(true)
        {
            return None;
        }
        if row.id != handle && row.properties.string(StringProperty::Id).as_ref() == Some(name) {
            if owner.is_some() {
                return None;
            }
            owner = Some(row.id);
        }
        let Some(parent) = layout.parent else { break };
        row = reader.get(parent)?;
    }
    let owner = owner?;
    let style = core.computed_style(owner)?;
    let points = match style.height {
        StyleValue::Length(units) => units as f32 / 64.,
        StyleValue::Points(bits) => f32::from_bits(bits),
        _ => return None,
    };
    (style.border_box && points.is_finite() && points >= 0.).then_some(owner)
}

pub(super) fn parse_core_gesture_commit(
    kind: exact_scene::NativeEvent,
    value: &str,
) -> Option<(exact_plan::EventKind, Vec<Value>)> {
    use exact_plan::EventKind;
    use exact_scene::NativeEvent;
    let pixel = |v: f64| v.is_finite() && (v as f32).is_finite();
    let parse_n = |s: &str, expected: usize| -> Option<Vec<f64>> {
        if s.len() > 256 {
            return None;
        }
        let mut out = Vec::with_capacity(expected);
        for part in s.split(',') {
            let v = part.parse::<f64>().ok()?;
            if !v.is_finite() {
                return None;
            }
            out.push(v);
        }
        (out.len() == expected).then_some(out)
    };
    match kind {
        NativeEvent::SwipeRight => value
            .is_empty()
            .then(|| (EventKind::Swiperight, Vec::new())),
        NativeEvent::SwipeLeft => value.is_empty().then(|| (EventKind::Swipeleft, Vec::new())),
        NativeEvent::DoubleTap => value.is_empty().then(|| (EventKind::Dblclick, Vec::new())),
        NativeEvent::LongPress => value.is_empty().then(|| (EventKind::Longpress, Vec::new())),
        NativeEvent::PanRelease => {
            let nums = parse_n(value, 2)?;
            Some((
                EventKind::Panrelease,
                vec![Value::Number(nums[0]), Value::Number(nums[1])],
            ))
        }
        NativeEvent::DetentRelease => {
            let nums = parse_n(value, 2)?;
            pixel(nums[0]).then(|| {
                (
                    EventKind::Detentrelease,
                    vec![Value::Number(nums[0]), Value::Number(nums[1])],
                )
            })
        }
        NativeEvent::HeightRelease => {
            let nums = parse_n(value, 2)?;
            (pixel(nums[0]) && nums[0] >= 0.0 && nums[0] <= f32::MAX as f64).then(|| {
                (
                    EventKind::Heightrelease,
                    vec![Value::Number(nums[0]), Value::Number(nums[1])],
                )
            })
        }
        NativeEvent::TransformRelease => {
            let nums = parse_n(value, 6)?;
            (pixel(nums[0])
                && pixel(nums[1])
                && pixel(nums[2])
                && nums[2] > 0.0
                && (nums[2] as f32) > 0.0)
                .then(|| {
                    (
                        EventKind::Transformrelease,
                        nums.into_iter().map(Value::Number).collect(),
                    )
                })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use exact_scene::NativeEvent;

    #[test]
    fn gesture_commit_core_parser_validates_domains_and_bounds() {
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::SwipeRight, ""),
            Some((exact_plan::EventKind::Swiperight, vec![]))
        );
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::SwipeLeft, "extra"),
            None
        );
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::DetentRelease, "-220,-12.5"),
            Some((
                exact_plan::EventKind::Detentrelease,
                vec![Value::Number(-220.0), Value::Number(-12.5)]
            ))
        );
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::HeightRelease, "-1,0"),
            None
        );
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::TransformRelease, "10,20,1.5,1,2,0.1"),
            Some((
                exact_plan::EventKind::Transformrelease,
                vec![
                    Value::Number(10.0),
                    Value::Number(20.0),
                    Value::Number(1.5),
                    Value::Number(1.0),
                    Value::Number(2.0),
                    Value::Number(0.1),
                ]
            ))
        );
        assert_eq!(
            parse_core_gesture_commit(NativeEvent::TransformRelease, "10,20,0,1,2,0.1"),
            None
        );
    }
}
