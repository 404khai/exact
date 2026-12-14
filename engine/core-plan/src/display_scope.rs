//! Inputs available to display choices at mount and during row replay.
use alloc::{vec, vec::Vec};
use exact_core::demand::bindings::DependencyOrder;
use exact_core_regions::template::component_scope;
use exact_plan::{ArmsId, BindingsRow, ComponentUsesId, Opcode, Plan, RegionKind};

// A fill enters its caller without adding a frame, as in core-regions' CallerScope.
// A shared fill can run at several sites. Check the read at each distinct caller
// depth, bounding the whole walk even if the decoded arms form a cycle.
fn guard_frames<const FILLS: bool, const SHARED: bool>(
    p: &Plan,
    mut arm: Option<ArmsId>,
    target: impl Fn(ArmsId, usize) -> bool,
    accepts: impl Fn(ArmsId, bool) -> bool,
) -> bool {
    let mut pending = Vec::new();
    let mut depth = 0;
    let mut across_fill = false;
    for _ in 0..=exact_plan::MAX_SITE_DEPTH {
        let Some(id) = arm else { return false };
        if FILLS {
            let mut callers = p
                .component_use_frames
                .iter()
                .filter(|f| f.slot_arm == arm)
                .map(|f| p.component_use(f.use_id).arm);
            if let Some(first) = callers.next() {
                if p.component_defs.iter().any(|d| d.arm == id) {
                    return false;
                }
                for other in callers {
                    if !SHARED {
                        return false;
                    }
                    if other != first && !pending.contains(&(other, depth)) {
                        if pending.len() == exact_plan::MAX_SITE_DEPTH {
                            return false;
                        }
                        pending.push((other, depth));
                    }
                }
                arm = first;
                across_fill = true;
                continue;
            }
        }
        if !target(id, depth) {
            arm = p.region(p.arm(id).region).arm;
            depth += 1;
            continue;
        }
        if !accepts(id, across_fill) {
            return false;
        }
        let Some(next) = pending.pop() else {
            return true;
        };
        (arm, depth) = next;
    }
    false
}

pub(super) fn guard_in_scope<const SHARED: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    owner: ArmsId,
    derive: Option<Readiness>,
) -> bool {
    guard_frames::<true, SHARED>(
        p,
        arm,
        |id, _| id == owner,
        |_, across_fill| !across_fill || !derive.is_some_and(|d| d.caller_only),
    ) && (derive.is_some() || captured(p, owner))
}

fn framed(p: &Plan, id: ComponentUsesId) -> bool {
    component_scope(p, id).captured
}

fn captured(p: &Plan, owner: ArmsId) -> bool {
    p.component_uses
        .iter()
        .enumerate()
        .all(|(i, u)| p.component_def(u.def).arm != owner || framed(p, ComponentUsesId(i as u32)))
}

pub(super) fn guard_payload<const COMPONENTS: bool, const FILLS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    depth: usize,
    op: Opcode,
) -> bool {
    guard_frames::<FILLS, true>(
        p,
        arm,
        |_, level| level == depth,
        |id, _| {
            let region = p.arm(id).region;
            if COMPONENTS && p.is_component_region(region) {
                return false;
            }
            let row = p.region(region);
            if op == Opcode::LoadBound {
                row.kind == RegionKind::Match && row.arms.start == id.0
            } else {
                row.kind == RegionKind::Each
            }
        },
    )
}

fn needs_live_call(p: &Plan, owner: ArmsId) -> bool {
    p.component_use_frames
        .iter()
        .any(|f| f.slot_arm == Some(owner))
        || p.component_uses.iter().enumerate().any(|(i, u)| {
            p.component_def(u.def).arm == owner
                && component_scope(p, ComponentUsesId(i as u32)).needs_call
        })
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Readiness {
    /// Must wait until root setup has initialized the late slots.
    late: bool,
    /// Scrolling cannot restore a call that supplies this input.
    live_call: bool,
    /// The owner has no captured frame for use in a slot fill.
    caller_only: bool,
    /// The input cannot be evaluated where it is read.
    unavailable: bool,
}

impl Readiness {
    fn combine(self, other: Self) -> Self {
        Self {
            late: self.late || other.late,
            live_call: self.live_call || other.live_call,
            caller_only: self.caller_only || other.caller_only,
            unavailable: self.unavailable || other.unavailable,
        }
    }
}

/// Per-admission answers for derives and local initializers shared by display guards.
pub struct DisplayScope<'p> {
    pub(super) plan: &'p Plan,
    pub(super) order: &'p [usize],
    pub(super) inputs: Option<Vec<Readiness>>,
    pub(super) windows: Vec<Option<exact_plan::NodesId>>,
}

type GuardInput = (ComponentUsesId, exact_plan::Code);

// The ordinary derive order sees prop placeholders. Here the caller's
// arguments and local initializers can also supply a display input.
fn caller_inputs(p: &Plan) -> (Vec<Vec<GuardInput>>, Vec<usize>) {
    let mut inputs = vec![Vec::new(); p.derives.len()];
    let mut calls = vec![0usize; p.arms.len()];
    for (i, caller) in p.component_uses.iter().enumerate() {
        let def = p.component_def(caller.def);
        calls[def.arm.0 as usize] += 1;
        for (prop, argument) in def.props.iter().zip(caller.args.iter()) {
            inputs[prop.0 as usize].push((ComponentUsesId(i as u32), p.arg(argument).expr));
        }
    }
    // Definitions can share a body. Leave a prop unavailable if any call
    // to that body would fall through to its placeholder.
    let mut order = input_order(p, &inputs);
    order.retain(|&i| {
        i >= p.derives.len()
            || p.derives[i].owner.is_none_or(|owner| {
                (!inputs[i].is_empty() && inputs[i].len() == calls[owner.0 as usize])
                    || p.component_prop(i as u32).is_none()
            })
    });
    (inputs, order)
}

fn input_order(p: &Plan, inputs: &[Vec<GuardInput>]) -> Vec<usize> {
    let slot_base = p.derives.len();
    let mut order = DependencyOrder::new(slot_base + p.slots.len());
    let rank = |order: &mut DependencyOrder, i, expr| {
        crate::code::Scan::default().walk(p.code(expr), |step| {
            let source = step.operand as usize;
            match step.op {
                Opcode::LoadDerive => order.reads(i, source),
                Opcode::LoadSlot => order.reads(i, slot_base + source),
                _ => {}
            }
        });
    };
    for (i, row) in p.derives.iter().enumerate() {
        let arguments = inputs.get(i).map_or(&[][..], Vec::as_slice);
        if arguments.is_empty() {
            rank(&mut order, i, row.body);
        } else {
            for &(_, expr) in arguments {
                rank(&mut order, i, expr);
            }
        }
    }
    // The renderer initializes each frame's slots in declaration order.
    let mut last = vec![None; p.arms.len()];
    for (i, slot) in p.slots.iter().enumerate() {
        if let Some(arm) = slot.owner {
            let id = slot_base + i;
            rank(&mut order, id, slot.init);
            if let Some(prev) = last[arm.0 as usize].replace(id) {
                order.reads(id, prev);
            }
        }
    }
    order.resolvable()
}

/// A binding reads in its node's frame. A derive reads in its own frame, even
/// when the node that uses it is deeper in the tree.
pub fn display_in_scope<const COMPONENTS: bool>(
    scope: &mut DisplayScope<'_>,
    node: &exact_plan::NodesRow,
    binding: &BindingsRow,
) -> bool {
    if !COMPONENTS && !scope.plan.component_defs.is_empty() {
        return false;
    }
    let check = |inputs: &[Readiness]| {
        !scope
            .reads::<COMPONENTS>(node.arm, binding.expr, inputs, false)
            .unavailable
    };
    if let Some(inputs) = &scope.inputs {
        return check(inputs);
    }
    let inputs = scope.input_readiness::<COMPONENTS>();
    let valid = check(&inputs);
    scope.inputs = Some(inputs);
    valid
}

impl DisplayScope<'_> {
    fn reads<const COMPONENTS: bool>(
        &self,
        arm: Option<ArmsId>,
        expr: exact_plan::Code,
        inputs: &[Readiness],
        nested: bool,
    ) -> Readiness {
        let p = self.plan;
        let mut ready = Readiness::default();
        let code = p.code(expr);
        let mut check_flow = false;
        crate::code::Scan::default().walk(code, |step| {
            let index = step.operand as usize;
            let owner = match step.op {
                Opcode::LoadSlot => {
                    let slot = &p.slots[index];
                    if slot.owner.is_some() {
                        ready.unavailable |= inputs[p.derives.len() + index].unavailable;
                    }
                    ready.late |= slot.late;
                    slot.owner
                }
                Opcode::LoadDerive => {
                    ready = ready.combine(inputs[index]);
                    p.derives[index].owner
                }
                Opcode::LoadItem | Opcode::LoadIndex | Opcode::LoadBound => {
                    if !guard_payload::<COMPONENTS, COMPONENTS>(p, arm, index, step.op) {
                        ready.unavailable = true;
                    }
                    return;
                }
                Opcode::LoadLocal
                | Opcode::BindLocal
                | Opcode::DropLocal
                | Opcode::Map
                | Opcode::Filter => {
                    check_flow = true;
                    return;
                }
                Opcode::Jump | Opcode::JumpIfNone | Opcode::JumpIfFalse => {
                    check_flow |= index == code.len();
                    return;
                }
                Opcode::LoadParam => {
                    ready.unavailable = true;
                    return;
                }
                _ => return,
            };
            if let Some(owner) = owner {
                let visible = if COMPONENTS {
                    let derive = (step.op == Opcode::LoadDerive).then(|| inputs[index]);
                    // The evaluator looks up a captured prop before it asks for
                    // the owner's frame. A local derive still needs that frame.
                    if !self.windows.is_empty()
                        && (nested || derive.is_some())
                        && needs_live_call(p, owner)
                    {
                        let prop = derive.is_some() && p.component_prop(index as u32).is_some();
                        ready.live_call |= !prop || !captured(p, owner);
                    }
                    guard_in_scope::<true>(p, arm, owner, derive)
                } else {
                    p.frame_cut(arm, Some(owner)).is_some()
                };
                if !visible {
                    ready.unavailable = true;
                }
            }
        });
        ready.unavailable |= check_flow && !crate::code::valid_guard_flow(code);
        ready.unavailable |= COMPONENTS
            && ready.live_call
            && arm.is_some_and(|a| self.windows.get(a.0 as usize).is_some_and(Option::is_some));
        ready
    }

    fn input_readiness<const COMPONENTS: bool>(&self) -> Vec<Readiness> {
        let p = self.plan;
        let unavailable = Readiness {
            unavailable: true,
            ..Readiness::default()
        };

        let callers = (COMPONENTS && !p.component_defs.is_empty()).then(|| caller_inputs(p));
        let locals = (callers.is_none() && p.slots.iter().any(|s| s.owner.is_some()))
            .then(|| input_order(p, &[]));
        let ordered = callers.as_ref().map(|(_, ids)| ids).or(locals.as_ref());
        let slots = if ordered.is_some() { p.slots.len() } else { 0 };
        let mut ready = vec![unavailable; p.derives.len() + slots];
        let mut blocked = vec![false; if slots == 0 { 0 } else { p.arms.len() }];
        for &i in ordered.map_or(self.order, Vec::as_slice) {
            let Some(row) = p.derives.get(i) else {
                if ordered.is_some() {
                    let slot = &p.slots[i - p.derives.len()];
                    if let Some(arm) = slot.owner {
                        // An unavailable initializer stops this arm before the next slot.
                        let failed = &mut blocked[arm.0 as usize];
                        if *failed
                            || self
                                .reads::<COMPONENTS>(slot.owner, slot.init, &ready, false)
                                .unavailable
                        {
                            *failed = true;
                            continue;
                        }
                    }
                    // A captured value no longer needs the initializer's frame.
                    ready[i] = Readiness::default();
                }
                continue;
            };
            let arguments = callers
                .as_ref()
                .map_or(&[][..], |(args, _)| args[i].as_slice());
            if let Some(mut input) = arguments
                .iter()
                .map(|&(id, expr)| {
                    // Framed calls capture arguments at depth zero. Lazy arguments
                    // run inside component_prop and need the live owner's frame.
                    let lazy = !self.windows.is_empty() && !framed(p, id);
                    self.reads::<COMPONENTS>(p.component_use(id).arm, expr, &ready, lazy)
                })
                .reduce(Readiness::combine)
            {
                // A prop evaluates its argument in the caller. The fill reads
                // the resulting value without entering the argument's frame.
                input.late |= input.caller_only;
                input.caller_only = false;
                ready[i] = input;
                continue;
            }
            let mut inputs = self.reads::<COMPONENTS>(row.owner, row.body, &ready, true);
            // state::mount installs a direct alias without reading the slot. Other settled
            // derives evaluate before late slot initialization.
            if row.unsettled
                || inputs == Readiness::default()
                || crate::direct(p.code(row.body), Opcode::LoadSlot).is_some()
            {
                inputs.caller_only |= COMPONENTS && row.owner.is_some_and(|id| !captured(p, id));
                ready[i] = inputs;
            }
        }
        ready
    }
}
