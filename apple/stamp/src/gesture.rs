use exact_core_plan::presentation;
pub use exact_core_plan::presentation::has_gesture;
use exact_plan::{BindingKind, BindingsRow, EventKind, NodesRow, Plan};
use exact_schema::StyleId;

/// A named drag handle needs the bridge even when it has no gesture program of its own.
pub fn needs_gesture_bridge(plan: &Plan) -> bool {
    use exact_schema::PropId::{self, HeightDragFor, ReorderFor, ReorderGroup, TransformDragFor};
    plan.nodes
        .iter()
        .any(|node| presentation::may_have_gesture(plan, &node))
        || plan
            .handlers
            .iter()
            .any(|h| h.event == EventKind::Reorderdrop)
        || plan.bindings.iter().any(|b| {
            b.kind == BindingKind::Prop
                && matches!(
                    PropId::from_wire(b.id),
                    Some(ReorderFor | ReorderGroup | TransformDragFor | HeightDragFor)
                )
        })
}

/// Check paired declarations once per node, even before product links exist.
pub fn presentation_styles(
    plan: &Plan,
    node: NodesRow,
    gesture: bool,
) -> impl FnMut(&BindingsRow) -> bool + '_ {
    let mut rotation = None;
    move |b| {
        if presentation::rotates(b)
            && !*rotation.get_or_insert_with(|| {
                presentation::rotation_on_node::<{ exact_core_plan::BOUND_STYLE }>(plan, &node)
            })
        {
            return false;
        }
        !(gesture && b.id == StyleId::LayoutTransition as u16) && presentation::carries(plan, b)
    }
}
