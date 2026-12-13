pub use exact_core_plan::presentation::has_gesture;
use exact_plan::{BindingKind, Plan};

/// The native bridge handles both authored gestures and drag-to-reorder lists.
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
