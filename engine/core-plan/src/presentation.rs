//! Apple timings are resolved once per plan and gated per mounted row. Rotation, scale,
//! opacity and dimensions come from the mounted row, including in keyed lists.
use crate::sites::{enclosing, literal_prop};
use exact_motion::{Easing, Property, TimingFunction, Transition, TransitionProperty, Transitions};
use exact_plan::{BindingKind, BindingsRow, EventKind, NodesId, NodesRow, Opcode, Plan, StrId};
use exact_scene::TransitionTiming;
use exact_schema::{PropId, StyleId};
use std::collections::BTreeMap;

/// Active policies, sorted by declaration, including drag handles and their targets.
pub type Policies = Box<[(u32, Presentation)]>;

#[derive(Debug, Default, Clone, Copy)]
pub struct Presentation {
    pub continuous: bool,
    /// Low two bits select auto, none, pan-x or pan-y. Bits 2 and 3
    /// request incremental pan deltas and the matching release velocity.
    pub touch: u32,
    /// Bits 0..3 select scale, opacity, translate and height respectively.
    /// Bit 5 binds translation to a scale pivot instead of a separate transition.
    pub transitions: u32,
    pub timing: [TransitionTiming; 4],
    /// Bit 4 governs the box independently of CSS property transitions.
    pub layout: TransitionTiming,
    /// A handle carries the distance to its ancestor, never a global id.
    pub depth: u32,
    pub photo: bool,
    pub target: bool,
}

pub fn hears_pan(plan: &Plan) -> bool {
    plan.handlers.iter().any(|h| h.event == EventKind::Pan)
}

pub fn rotates(b: &BindingsRow) -> bool {
    b.kind == BindingKind::Style
        && matches!(
            StyleId::from_bit(b.id.into()),
            Some(StyleId::Rotate | StyleId::RotateAxis)
        )
}

/// Both fields come from one expression. Repeated declarations must agree in
/// order so the winning angle keeps its own axis.
pub(crate) fn rotation_on_node<const SELECT: u32>(p: &Plan, node: &NodesRow) -> bool {
    let fields = |style| {
        node.bindings
            .iter()
            .map(|id| p.binding(id))
            .filter(move |b| b.kind == BindingKind::Style && b.id == style as u16)
    };
    let mut axes = fields(StyleId::RotateAxis);
    let Some(gesture) = gesture_owner(p, node) else {
        return false;
    };
    fields(StyleId::Rotate).all(|angle| {
        axes.next()
            .is_some_and(|axis| p.code(axis.expr) == p.code(angle.expr))
            && (SELECT & crate::BOUND_STYLE == 0 || rotation_inputs(p, node, &angle).is_some())
            && (gesture == Gesture::Absent || carries_on_gesture(p, &angle))
    }) && axes.next().is_none()
}

pub fn selects(b: &BindingsRow) -> bool {
    rotates(b) || resolves_policy(b)
}

/// Rotation selects the UIKit presenter but needs only the mounted paint values.
pub(crate) fn resolves_policy(b: &BindingsRow) -> bool {
    match b.kind {
        BindingKind::Prop => matches!(
            PropId::from_wire(b.id),
            Some(PropId::HeightDragFor | PropId::TransformDragFor)
        ),
        BindingKind::Style => matches!(
            StyleId::from_bit(b.id.into()),
            Some(
                StyleId::CornerShape
                    | StyleId::TouchAction
                    | StyleId::Transition
                    | StyleId::LayoutTransition
                    | StyleId::TransformOrigin
            )
        ),
    }
}

/// The gesture presenter owns an affine transform and accepts rotation around z.
pub fn planar_rotation(([x, y, z], angle): ([f32; 3], f32)) -> Option<f32> {
    (x == 0. && y == 0.).then_some(if z < 0. { -angle } else { angle })
}

impl Presentation {
    pub fn styled(self) -> bool {
        self.continuous || self.touch != 0 || self.transitions != 0 || self.target
    }

    fn timing(row: &Transition) -> Option<TransitionTiming> {
        let mut t = TransitionTiming {
            duration: row.duration as f32,
            delay: row.delay as f32,
            ..Default::default()
        };
        if !t.delay.is_finite() || !t.duration.is_finite() {
            return None;
        }
        t.curve = match row.timing {
            TimingFunction::Easing(Easing::Linear) => 0,
            TimingFunction::Easing(Easing::Ease) => 1,
            TimingFunction::Easing(Easing::EaseIn) => 2,
            TimingFunction::Easing(Easing::EaseOut) => 3,
            TimingFunction::Easing(Easing::EaseInOut) => 4,
            TimingFunction::Easing(Easing::CubicBezier { x1, y1, x2, y2 }) => {
                [t.x1, t.y1, t.x2, t.y2] = [x1, y1, x2, y2].map(|n| n as f32);
                if !t.y1.is_finite() || !t.y2.is_finite() {
                    return None;
                }
                6
            }
            TimingFunction::Spring(spring) => {
                t.stiffness = spring.stiffness as f32;
                t.damping = spring.damping as f32;
                t.mass = spring.mass as f32;
                if !t.stiffness.is_finite()
                    || t.stiffness <= 0.0
                    || !t.damping.is_finite()
                    || !t.mass.is_finite()
                    || t.mass <= 0.0
                {
                    return None;
                }
                t.duration = spring.settle_time(1., 0.) as f32;
                5
            }
            _ => return None,
        };
        Some(t)
    }

    fn transition(&mut self, text: &str, layout: bool) -> Option<()> {
        let rows = Transitions::parse(text).ok()?;
        if layout {
            self.transitions &= !16;
            if let Some(row) = rows.matching(Property::Layout) {
                self.layout = Self::timing(row)?;
                self.transitions |= 16;
            }
            return Some(());
        }
        self.transitions &= 16;
        for row in &rows.0 {
            let slot = match row.property {
                TransitionProperty::Property(Property::Scale) => 0,
                TransitionProperty::Property(Property::Opacity) => 1,
                TransitionProperty::Property(Property::Translate) => 2,
                TransitionProperty::Property(Property::Height) => 3,
                _ => return None,
            };
            // As in Transitions::matching, the last declaration for a property wins.
            self.timing[slot] = Self::timing(row)?;
            self.transitions |= 1 << slot;
        }
        Some(())
    }

    fn style(&mut self, plan: &Plan, b: &BindingsRow) -> Option<()> {
        let id = StyleId::from_bit(b.id.into())?;
        if matches!(id, StyleId::Transition | StyleId::LayoutTransition)
            && crate::direct(plan.code(b.expr), Opcode::Str).is_none()
        {
            // Compile one timing list per declaration. Each mounted instance
            // chooses between the list and none without parsing on a drag.
            let mut list = None;
            crate::code::guarded_values::<{ u32::MAX }>(plan, b, |value| {
                let text = value.as_str()?.trim();
                if text != "none" {
                    if list.as_deref().is_some_and(|old| old != text) {
                        return None;
                    }
                    list = Some(text.to_owned());
                }
                Some(())
            })?;
            return self.transition(
                list.as_deref().unwrap_or("none"),
                id == StyleId::LayoutTransition,
            );
        }
        let text = plan.str(StrId(crate::direct(plan.code(b.expr), Opcode::Str)?));
        match id {
            StyleId::TouchAction => {
                self.touch = match text {
                    "auto" => 0,
                    "none" => 1,
                    "pan-x" => 2,
                    "pan-y" => 3,
                    _ => return None,
                }
            }
            StyleId::CornerShape => {
                self.continuous = match text {
                    "squircle" | "-exact-continuous" => true,
                    "round" => false,
                    _ => return None,
                }
            }
            StyleId::Transition | StyleId::LayoutTransition => {
                return self.transition(text, id == StyleId::LayoutTransition)
            }
            _ => return None,
        }
        Some(())
    }
}

// A slot may belong to the enclosing instance. A settled derive runs at the root.
fn input_type(
    p: &Plan,
    arm: Option<exact_plan::ArmsId>,
    op: Opcode,
    id: u32,
) -> Option<exact_plan::TypesId> {
    match op {
        Opcode::LoadSlot => {
            let id = exact_plan::SlotsId(id);
            let slot = p.slot(id);
            (!slot.late
                && p.route_hold_slot() != Some(id)
                && slot
                    .owner
                    .is_none_or(|a| crate::grid_guard_in_scope(p, arm, a)))
            .then_some(slot.ty)
        }
        Opcode::LoadDerive => {
            let row = &p.derives[id as usize];
            (!row.unsettled && row.owner.is_none()).then_some(row.ty)
        }
        _ => None,
    }
}

// The value scan checks the literal arms. Check each scalar predicate in the
// frame of this mount. Both paths into a decision must agree on the stack.
fn rotation_inputs(plan: &Plan, node: &NodesRow, b: &BindingsRow) -> Option<()> {
    use exact_plan::{bytecode::instructions, Opcode as Op, TypeKind as Kind};
    if crate::literal_value(plan, b).is_some() {
        return Some(());
    }
    let (body, arm) = match crate::direct(plan.code(b.expr), Op::LoadDerive) {
        Some(id) => {
            input_type(plan, None, Op::LoadDerive, id)?;
            (plan.derives[id as usize].body, None)
        }
        None => (b.expr, node.arm),
    };
    let mut stack = Vec::new();
    let mut joins = BTreeMap::new();
    let mut falls_through = true;
    let mut ops = instructions(plan.code(body));
    while let Some(step) = ops.next() {
        let step = step.ok()?;
        let incoming: Option<Option<Kind>> = joins.remove(&step.pc);
        if !falls_through {
            stack.clear();
            stack.extend(incoming?);
            falls_through = true;
        } else if incoming.is_some_and(|ty| ty.as_slice() != stack) {
            return None;
        }
        let arg = step.args[0];
        let kind = match step.op {
            Op::Bool => Kind::Bool,
            Op::Str => Kind::String,
            Op::Number => Kind::Number,
            Op::LoadSlot | Op::LoadDerive => {
                plan.type_(input_type(plan, arm, step.op, arg as u32)?).kind
            }
            Op::LoadItem | Op::LoadBound | Op::LoadIndex => {
                let source = crate::lists::guard_source(plan, arm, arg, step.op == Op::LoadBound)?;
                if step.op == Op::LoadIndex {
                    Kind::Number
                } else {
                    payload_kind(plan, source, step.op)?
                }
            }
            Op::Neg if stack.last() == Some(&Kind::Number) => continue,
            Op::Not if stack.last() == Some(&Kind::Bool) => continue,
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let right = stack.pop()?;
                if stack.pop()? != right
                    || (right == Kind::Bool && !matches!(step.op, Op::Eq | Op::Ne))
                {
                    return None;
                }
                Kind::Bool
            }
            Op::JumpIfFalse | Op::Jump => {
                let target = match (step.op, stack.as_slice()) {
                    (Op::JumpIfFalse, [Kind::Bool]) => {
                        stack.clear();
                        None
                    }
                    (Op::Jump, [value]) => {
                        falls_through = false;
                        Some(*value)
                    }
                    _ => return None,
                };
                if joins
                    .insert(arg as usize, target)
                    .is_some_and(|ty| ty != target)
                {
                    return None;
                }
                continue;
            }
            Op::Return => {
                return (matches!(stack.as_slice(), [Kind::Number | Kind::String])
                    && joins.is_empty()
                    && ops.next().is_none())
                .then_some(());
            }
            _ => return None,
        };
        if !matches!(kind, Kind::Bool | Kind::Number | Kind::String) {
            return None;
        }
        stack.push(kind);
    }
    None
}

fn payload_kind(
    p: &Plan,
    source: &exact_plan::RegionsRow,
    op: Opcode,
) -> Option<exact_plan::TypeKind> {
    use exact_plan::{bytecode::instructions, Opcode as Op, TypeKind as Kind};
    let body = p.code(source.subject);
    for load in [Op::LoadSlot, Op::LoadDerive] {
        if let Some(id) = crate::direct(body, load) {
            let row = p.type_(input_type(p, source.arm, load, id)?);
            return match (op, row.kind) {
                (Op::LoadItem, Kind::List) | (Op::LoadBound, Kind::Option) => {
                    Some(p.type_(row.elem?).kind)
                }
                _ => None,
            };
        }
    }
    let mut kind = None;
    let mut count = 0;
    let mut ops = instructions(body);
    loop {
        let i = ops.next()?.ok()?;
        let next = match i.op {
            Op::Bool => Kind::Bool,
            Op::Str => Kind::String,
            Op::Number => Kind::Number,
            Op::List if op == Op::LoadItem && count == i.args[0] => break,
            Op::Some if op == Op::LoadBound && count == 1 => break,
            _ => return None,
        };
        if kind.replace(next).is_some_and(|k| k != next) {
            return None;
        }
        count += 1;
    }
    (ops.next()?.ok()?.op == Op::Return && ops.next().is_none()).then_some(kind?)
}

/// Check all choices and report whether any can move the box.
fn rotation_choices(plan: &Plan, b: &BindingsRow, planar: bool) -> Option<bool> {
    let ty =
        crate::direct(plan.code(b.expr), Opcode::LoadDerive).map(|id| plan.derives[id as usize].ty);
    let mut moves = false;
    let mut check = |value: exact_plan::Value| {
        if ty.is_some_and(|ty| !value.conforms(plan, ty))
            || value
                .as_str()
                .is_some_and(|s| crate::theme::any_token(plan, s).is_some())
        {
            return None;
        }
        let rotation = crate::paint::rotation(&value)?;
        moves |= rotation.1 != 0.;
        (!planar || planar_rotation(rotation).is_some()).then_some(())
    };
    if let Some(value) = crate::literal_value(plan, b) {
        check(value)?;
    } else {
        // Persisted or host-supplied state can select an angle but cannot bound its values.
        let expr = crate::code::value_expr(plan, b)?;
        if crate::direct(plan.code(expr), Opcode::LoadSlot).is_some() {
            return None;
        }
        crate::code::guarded_values::<0>(plan, b, check)?;
    }
    Some(moves)
}

pub fn carries(plan: &Plan, binding: &BindingsRow) -> bool {
    if rotates(binding) {
        return rotation_choices(plan, binding, false).is_some();
    }
    binding.kind == BindingKind::Style
        && (binding.id == StyleId::Scale as u16
            || (resolves_policy(binding) && Presentation::default().style(plan, binding).is_some()))
}

/// AppKit plays scale, opacity and translation on the backing layer.
pub(crate) fn appkit_transition(plan: &Plan, binding: &BindingsRow) -> bool {
    let mut policy = Presentation::default();
    policy.style(plan, binding).is_some() && policy.transitions & !0b111 == 0
}

pub fn carries_on_gesture(plan: &Plan, binding: &BindingsRow) -> bool {
    rotates(binding) && rotation_choices(plan, binding, true).is_some()
}

fn drag(plan: &Plan, handle: NodesId, photo: bool) -> Option<(NodesId, u32)> {
    let node = plan.node(handle);
    let prop = if photo {
        PropId::TransformDragFor
    } else {
        PropId::HeightDragFor
    };
    let name = literal_prop(plan, &node, prop)?;
    let hears = |kind| node.handlers.iter().any(|h| plan.handler(h).event == kind);
    if !(if photo {
        hears(EventKind::Transformrelease) && hears(EventKind::Transformgeometry)
    } else {
        hears(EventKind::Heightrelease)
    }) {
        return None;
    }
    let mut parent = handle;
    let mut found = None;
    for depth in 1..=plan.nodes.len() as u32 {
        let Some(id) = enclosing(plan, parent) else {
            break;
        };
        parent = id;
        if literal_prop(plan, &plan.node(id), PropId::Id) == Some(name) {
            if found.is_some() || (photo && enclosing(plan, id).is_none()) {
                return None;
            }
            found = Some((id, depth));
        }
    }
    found
}

/// A missing, ambiguous or computed target must not leave an inert handle.
pub fn invalid_handles(plan: &Plan) -> impl Iterator<Item = (u32, &'static str)> + '_ {
    plan.nodes.iter().enumerate().filter_map(|(i, node)| {
        let prop = |id: PropId| {
            node.bindings
                .iter()
                .map(|b| plan.binding(b))
                .any(|b| b.kind == BindingKind::Prop && b.id == id as u16)
        };
        let photo = prop(PropId::TransformDragFor);
        let sheet = prop(PropId::HeightDragFor);
        let geometry = node
            .handlers
            .iter()
            .any(|h| plan.handler(h).event == EventKind::Transformgeometry);
        if !photo && !sheet && !geometry {
            return None;
        }
        let handle = NodesId(i as u32);
        if photo == sheet || photo != geometry || drag(plan, handle, photo).is_none() {
            return Some((
                handle.0,
                if photo || geometry {
                    "transformDragFor"
                } else {
                    "heightDragFor"
                },
            ));
        }
        None
    })
}

pub fn resolve(plan: &Plan) -> Policies {
    let mut rows = BTreeMap::<u32, Presentation>::new();
    for (i, node) in plan.nodes.iter().enumerate() {
        let mut row = Presentation::default();
        for b in node
            .bindings
            .iter()
            .map(|id| plan.binding(id))
            .filter(resolves_policy)
        {
            if b.kind == BindingKind::Style {
                row.style(plan, &b);
            } else {
                let photo = b.id == PropId::TransformDragFor as u16;
                if let Some((target, depth)) = drag(plan, NodesId(i as u32), photo) {
                    rows.entry(target.0).or_default().target = true;
                    row.depth = depth;
                    row.photo = photo;
                }
            }
        }
        let hears = |event| {
            node.handlers
                .iter()
                .any(|id| plan.handler(id).event == event)
        };
        if hears(EventKind::Pan) {
            row.touch |= if hears(EventKind::Panrelease) {
                4 | 8
            } else {
                4
            };
        }
        if row.styled() || row.depth != 0 {
            let entry = rows.entry(i as u32).or_default();
            row.target = entry.target;
            *entry = row;
        }
    }
    rows.into_iter().collect()
}

/// A scale uses the translation channel to keep its pivot still. A separately
/// authored translation or gesture must retain its own timing and position.
pub fn scale_origin(plan: &Plan, node: &NodesRow, b: &BindingsRow) -> bool {
    b.kind == BindingKind::Style
        && b.id == StyleId::TransformOrigin as u16
        && crate::direct(plan.code(b.expr), Opcode::Str).is_some()
        && !has_gesture(plan, node)
        && !node
            .bindings
            .iter()
            .map(|id| plan.binding(id))
            .any(|binding| {
                binding.kind == BindingKind::Style
                    && matches!(
                        StyleId::from_bit(binding.id.into()),
                        Some(
                            StyleId::Translate
                                | StyleId::TranslatePercent
                                | StyleId::TranslateZ
                                | StyleId::Rotate
                                | StyleId::RotateAxis
                                | StyleId::LayoutTransition
                        )
                    )
            })
}

pub fn has_gesture(plan: &Plan, node: &NodesRow) -> bool {
    matches!(
        gesture_owner(plan, node),
        Some(Gesture::Optional | Gesture::Present)
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gesture {
    Absent,
    Optional,
    Present,
}

/// A gesture row takes the transform while its key is present. NativeProps
/// omits an absent optional value, so a changing gesture can need both hosts.
pub fn uses_box_transform(plan: &Plan, node: &NodesRow, binding: &BindingsRow) -> bool {
    if resolves_policy(binding) {
        return true;
    }
    if binding.kind != BindingKind::Style {
        return false;
    }
    let moves = match StyleId::from_bit(binding.id.into()) {
        Some(StyleId::Rotate) => rotation_choices(plan, binding, false) != Some(false),
        Some(StyleId::Scale) => {
            !matches!(crate::literal_value(plan, binding), Some(exact_plan::Value::Number(n)) if n as f32 == 1.)
        }
        _ => false,
    };
    moves && gesture_owner(plan, node) != Some(Gesture::Present)
}

/// A decoded dataset can supply the serialized value directly. An open
/// string cannot establish which presenter owns the transform.
fn gesture_owner(plan: &Plan, node: &NodesRow) -> Option<Gesture> {
    let mut datasets = node
        .bindings
        .iter()
        .map(|id| plan.binding(id))
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::Dataset as u16);
    let Some(dataset) = datasets.next() else {
        return Some(Gesture::Absent);
    };
    if datasets.next().is_some() {
        return None;
    }
    if let Some(id) = crate::direct(plan.code(dataset.expr), Opcode::Str) {
        return Some(if gesture_spec(plan.str(StrId(id))).is_some() {
            Gesture::Present
        } else {
            Gesture::Absent
        });
    }
    gesture_dataset(plan, dataset.expr)
}

pub fn gesture_spec(dataset: &str) -> Option<String> {
    // NativeProps emits compact JSON and escapes quotes inside dataset values.
    let (_, rest) = dataset.split_once("\"exact-gesture\":\"")?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

// Dataset keys are unconditional literals. A branch may compute a value,
// but a key written on just one path cannot establish gesture ownership.
fn gesture_dataset(plan: &Plan, code: exact_plan::Code) -> Option<Gesture> {
    use exact_plan::{bytecode::instructions, Opcode as Op, Stdlib, TypesId};
    let mut stack: Vec<Option<bool>> = Vec::new();
    let mut joins = BTreeMap::new();
    let mut next = 0;
    let mut ops = instructions(plan.code(code));
    while let Some(instruction) = ops.next() {
        let op = instruction.ok()?;
        if op.pc < next {
            continue;
        }
        if let Some(depth) = joins.remove(&op.pc) {
            if op.pc != next && depth != stack.len() {
                return None;
            }
            stack.resize(depth, None);
        }
        let id = op.args[0] as usize;
        let pop = match op.op {
            Op::NativeProps => {
                if !joins.is_empty()
                    || stack.len() != 2 * id
                    || ops.next()?.ok()?.op != Op::Return
                    || ops.next().is_some()
                {
                    return None;
                }
                let mut gesture = Gesture::Absent;
                for pair in stack.chunks_exact(2) {
                    if pair[0]? {
                        if pair[1].is_some() {
                            return Some(Gesture::Present);
                        }
                        gesture = Gesture::Optional;
                    }
                }
                return Some(gesture);
            }
            Op::Jump | Op::JumpIfFalse | Op::JumpIfNone => {
                if op.op == Op::JumpIfFalse {
                    stack.pop()?;
                }
                if joins
                    .insert(id, stack.len())
                    .is_some_and(|n| n != stack.len())
                {
                    return None;
                }
                if op.op == Op::Jump {
                    next = *joins.first_key_value()?.0;
                }
                continue;
            }
            Op::Map | Op::Filter => {
                next = id;
                1
            }
            Op::DropLocal => continue,
            Op::Some | Op::Unwrap | Op::Field | Op::Neg | Op::Not => 1,
            Op::Pop | Op::BindLocal => {
                stack.pop()?;
                continue;
            }
            Op::Call => Stdlib::from_wire(id as u8)?.arity(),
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
            Op::Return
            | Op::Send
            | Op::Command
            | Op::StoreSlot
            | Op::Refresh
            | Op::MoreResource
            | Op::RetryResource => return None,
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
        let start = stack.len().checked_sub(pop)?;
        stack.truncate(start);
        stack.push(
            (joins.is_empty() && op.op == Op::Str)
                .then(|| plan.str(StrId(id as u32)) == "exact-gesture"),
        );
    }
    None
}
