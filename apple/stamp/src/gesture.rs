use exact_plan::{
    bytecode::instructions, BindingKind, Code, NodesRow, Opcode as Op, Plan, Stdlib, StrId, TypesId,
};

/// A named drag handle needs the bridge even when it has no gesture program of its own.
pub fn needs_gesture_bridge(plan: &Plan) -> bool {
    use exact_plan::EventKind;
    use exact_schema::PropId::{self, HeightDragFor, ReorderFor, ReorderGroup, TransformDragFor};
    plan.nodes.iter().any(|node| has_gesture(plan, &node))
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

pub fn has_gesture(plan: &Plan, node: &NodesRow) -> bool {
    node.bindings.iter().map(|id| plan.binding(id)).any(|b| {
        b.kind == BindingKind::Prop
            && b.id == exact_schema::PropId::Dataset as u16
            && gesture_dataset(plan, b.expr)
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

// Dataset keys are unconditional literals. Follow one path through each value
// expression and track which stack entries still hold the reserved literal.
fn gesture_dataset(plan: &Plan, code: Code) -> bool {
    let mut stack = Vec::new();
    let mut next = 0;
    for instruction in instructions(plan.code(code)) {
        let Ok(op) = instruction else { return false };
        if op.pc < next {
            continue;
        }
        let id = op.args[0] as usize;
        let pop = match op.op {
            Op::NativeProps => {
                return stack.len() == 2 * id && stack.iter().step_by(2).any(|&key| key)
            }
            Op::Jump | Op::Map | Op::Filter => {
                next = id;
                continue;
            }
            Op::JumpIfNone
            | Op::DropLocal
            | Op::Some
            | Op::Unwrap
            | Op::Field
            | Op::Neg
            | Op::Not => continue,
            Op::JumpIfFalse | Op::Pop | Op::BindLocal => {
                stack.pop();
                continue;
            }
            Op::Call => match Stdlib::from_wire(id as u8) {
                Some(f) => f.arity(),
                None => return false,
            },
            Op::List => id,
            Op::Record => plan.type_(TypesId(id as u32)).fields.len as usize,
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Rem
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge
            | Op::Concat => 2,
            Op::Return | Op::Send | Op::Command | Op::StoreSlot => return false,
            Op::Refresh | Op::MoreResource | Op::RetryResource => return false,
            Op::Number
            | Op::Bool
            | Op::Str
            | Op::None
            | Op::Unit
            | Op::LoadSlot
            | Op::LoadDerive
            | Op::LoadResource
            | Op::LoadParam
            | Op::LoadItem
            | Op::LoadIndex
            | Op::LoadBound
            | Op::LoadLocal
            | Op::PendingResource
            | Op::FailedResource
            | Op::CurrentResource
            | Op::FailureResource
            | Op::HasMoreResource
            | Op::CappedResource
            | Op::PendingMoreResource
            | Op::FailedMoreResource
            | Op::FailureMoreResource
            | Op::PendingMutation
            | Op::FailedMutation
            | Op::FailureMutation => 0,
        };
        let Some(start) = stack.len().checked_sub(pop) else {
            return false;
        };
        stack.truncate(start);
        stack.push(op.op == Op::Str && plan.str(StrId(id as u32)) == "exact-gesture");
    }
    false
}
