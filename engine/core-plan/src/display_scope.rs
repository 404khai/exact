//! Inputs available to display choices at mount and during row replay.
use alloc::{vec, vec::Vec};
use exact_plan::{ArmsId, BindingsRow, ComponentUsesId, Opcode, Plan, RegionKind};

// Match core-regions’ CallerScope. A fill enters its caller without adding a frame.
fn guard_frames<const COMPONENTS: bool>(
    p: &Plan,
    mut arm: Option<ArmsId>,
) -> impl Iterator<Item = (ArmsId, bool)> + '_ {
    let mut across_fill = false;
    let mut steps = 0..=exact_plan::MAX_SITE_DEPTH;
    core::iter::from_fn(move || {
        for _ in steps.by_ref() {
            let id = arm?;
            if COMPONENTS {
                let mut fills = p.component_use_frames.iter().filter(|f| f.slot_arm == arm);
                if let Some(fill) = fills.next() {
                    if fills.next().is_some() || p.component_defs.iter().any(|d| d.arm == id) {
                        return None;
                    }
                    across_fill = true;
                    arm = p.component_use(fill.use_id).arm;
                    continue;
                }
            }
            arm = p.region(p.arm(id).region).arm;
            return Some((id, across_fill));
        }
        None
    })
}

pub(super) fn guard_in_scope(
    p: &Plan,
    arm: Option<ArmsId>,
    owner: ArmsId,
    derive: Option<Readiness>,
) -> bool {
    let Some((_, across_fill)) = guard_frames::<true>(p, arm).find(|&(id, _)| id == owner) else {
        return false;
    };
    if let Some(ready) = derive {
        return !across_fill || ready != Readiness::CallerOnly;
    }
    captured(p, owner)
}

fn framed(p: &Plan, id: ComponentUsesId) -> bool {
    p.def_frame(p.component_use(id).def).is_some() || p.use_frame(id).is_some()
}

fn captured(p: &Plan, owner: ArmsId) -> bool {
    p.component_uses
        .iter()
        .enumerate()
        .all(|(i, u)| p.component_def(u.def).arm != owner || framed(p, ComponentUsesId(i as u32)))
}

fn guard_payload<const COMPONENTS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    depth: usize,
    op: Opcode,
) -> bool {
    let Some((id, _)) = guard_frames::<COMPONENTS>(p, arm).nth(depth) else {
        return false;
    };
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
}

// The most restrictive input determines where a derive can run.
// Window replay restores enclosing items and captured slots. It cannot enter
// a component frame. A caller-only derive also loses its frame in a slot fill.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Readiness {
    Early,
    Late,
    Component,
    CallerOnly,
    Unavailable,
}

/// Per-admission answers for derives shared by display guards.
pub struct DisplayScope<'p> {
    pub(super) plan: &'p Plan,
    pub(super) order: &'p [usize],
    pub(super) derives: Option<Vec<Readiness>>,
    pub(super) windows: Vec<Option<exact_plan::NodesId>>,
}

type GuardInput = (ComponentUsesId, exact_plan::Code);

// A forwarded prop depends on its callers' expressions. These edges are
// absent from the normal derive order, which sees only prop placeholders.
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
    let mut order = exact_core::demand::bindings::DependencyOrder::new(p.derives.len());
    for (i, arguments) in inputs.iter().enumerate() {
        let mut rank = |expr| {
            crate::code::Scan::default().walk(p.code(expr), |step| {
                if step.op == Opcode::LoadDerive {
                    order.reads(i, step.operand as usize);
                }
            });
        };
        if arguments.is_empty() {
            rank(p.derives[i].body);
        } else {
            for &(_, expr) in arguments {
                rank(expr);
            }
        }
    }
    // Definitions can share a body. Leave a prop unavailable if any call
    // to that body would fall through to its placeholder.
    let mut order = order.finish().unwrap_or_default();
    order.retain(|&i| {
        p.derives[i].owner.is_none_or(|owner| {
            inputs[i].len() == calls[owner.0 as usize] || p.component_prop(i as u32).is_none()
        })
    });
    (inputs, order)
}

/// A binding reads in its node's frame. A derive reads in its own frame, even
/// when the node that uses it is deeper in the tree.
pub fn display_in_scope<const COMPONENTS: bool>(
    scope: &mut DisplayScope<'_>,
    node: &exact_plan::NodesRow,
    binding: &BindingsRow,
) -> bool {
    let p = scope.plan;
    if !COMPONENTS && !p.component_defs.is_empty() {
        return false;
    }
    use Readiness::{CallerOnly, Component, Early, Late, Unavailable};
    let reads = |arm, expr, derives: &[Readiness], nested: bool| {
        let mut ready = Early;
        let mut has_locals = false;
        crate::code::Scan::default().walk(p.code(expr), |step| {
            let index = step.operand as usize;
            let owner = match step.op {
                Opcode::LoadSlot => {
                    let slot = &p.slots[index];
                    if slot.late {
                        ready = ready.max(Late);
                    }
                    slot.owner
                }
                Opcode::LoadDerive => {
                    ready = ready.max(derives[index]);
                    p.derives[index].owner
                }
                Opcode::LoadItem | Opcode::LoadIndex | Opcode::LoadBound => {
                    if !guard_payload::<COMPONENTS>(p, arm, index, step.op) {
                        ready = Unavailable;
                    }
                    return;
                }
                Opcode::LoadLocal
                | Opcode::BindLocal
                | Opcode::DropLocal
                | Opcode::Map
                | Opcode::Filter => {
                    has_locals = true;
                    return;
                }
                Opcode::LoadParam => {
                    ready = Unavailable;
                    return;
                }
                _ => return,
            };
            if let Some(owner) = owner {
                let visible = if COMPONENTS {
                    let derive = (step.op == Opcode::LoadDerive).then(|| derives[index]);
                    // A direct slot read can use the captured value. Nested evaluation
                    // also checks the owner's position in the live frame chain.
                    if !scope.windows.is_empty()
                        && (nested || derive.is_some())
                        && p.is_component_region(p.arm(owner).region)
                    {
                        ready = ready.max(Component);
                    }
                    guard_in_scope(p, arm, owner, derive)
                } else {
                    p.frame_cut(arm, Some(owner)).is_some()
                };
                if !visible {
                    ready = Unavailable;
                }
            }
        });
        if has_locals && !crate::code::locals_in_scope(p.code(expr)) {
            return Unavailable;
        }
        if COMPONENTS
            && matches!(ready, Component | CallerOnly)
            && arm.is_some_and(|a| scope.windows.get(a.0 as usize).is_some_and(Option::is_some))
        {
            return Unavailable;
        }
        ready
    };
    let derives = scope.derives.get_or_insert_with(|| {
        let mut ready = vec![Unavailable; p.derives.len()];
        let callers = (COMPONENTS && p.component_defs.iter().any(|d| d.props.len != 0))
            .then(|| caller_inputs(p));
        let order = callers.as_ref().map_or(scope.order, |(_, ids)| ids);
        for &i in order {
            let Some(row) = p.derives.get(i) else {
                continue;
            };
            let arguments = callers
                .as_ref()
                .map_or(&[][..], |(args, _)| args[i].as_slice());
            if let Some(input) = arguments
                .iter()
                .map(|&(id, expr)| {
                    // Framed calls capture arguments at depth zero. Lazy arguments
                    // run inside component_prop and need the live owner's frame.
                    let lazy = !scope.windows.is_empty() && !framed(p, id);
                    reads(p.component_use(id).arm, expr, &ready, lazy)
                })
                .max()
            {
                // A prop evaluates its argument in the caller. The fill reads
                // the resulting value without entering the argument's frame.
                ready[i] = if input == CallerOnly { Late } else { input };
                continue;
            }
            let inputs = reads(row.owner, row.body, &ready, true);
            // state::mount installs a direct alias without reading the slot. Other settled
            // derives evaluate before late slot initialization.
            if row.unsettled
                || inputs == Early
                || crate::direct(p.code(row.body), Opcode::LoadSlot).is_some()
            {
                ready[i] = if COMPONENTS && row.owner.is_some_and(|id| !captured(p, id)) {
                    inputs.max(CallerOnly)
                } else {
                    inputs
                };
            }
        }
        ready
    });
    reads(node.arm, binding.expr, derives, false) != Unavailable
}
