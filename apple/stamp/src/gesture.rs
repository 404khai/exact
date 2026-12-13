pub use exact_core_plan::presentation::has_gesture;
use exact_plan::{BindingKind, Plan};

/// A named drag handle needs the bridge even when it has no gesture program of its own.
pub fn needs_gesture_bridge(plan: &Plan) -> bool {
    use exact_plan::EventKind;
    use exact_schema::PropId;
    plan.nodes.iter().any(|node| has_gesture(plan, &node))
        || plan
            .handlers
            .iter()
            .any(|h| h.event == EventKind::Reorderdrop)
        || plan.bindings.iter().any(|b| {
            b.kind == BindingKind::Prop
                && matches!(
                    PropId::from_wire(b.id),
                    Some(
                        PropId::ReorderFor
                            | PropId::ReorderGroup
                            | PropId::TransformDragFor
                            | PropId::HeightDragFor
                    )
                )
        })
}

/// Gesture nodes apply rotation through an affine matrix and own their geometry.
pub fn presentation_style(plan: &Plan, b: &exact_plan::BindingsRow, gesture: bool) -> bool {
    use exact_schema::StyleId;
    if gesture {
        match StyleId::from_bit(b.id.into()) {
            Some(StyleId::Rotate | StyleId::RotateAxis) => {
                return exact_core_plan::presentation::carries_on_gesture(plan, b)
            }
            Some(StyleId::LayoutTransition) => return false,
            _ => {}
        }
    }
    exact_core_plan::presentation::carries(plan, b)
}
