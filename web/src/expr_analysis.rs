use super::{lower_checked, Entry, Scope};
use crate::plan::Plan;
use exact_plan::{Code, Opcode, Value};
use std::collections::BTreeSet;

pub(crate) fn capture_thunk(plan: &Plan, derive: &exact_plan::DerivesRow) -> bool {
    derive.unsettled
        && crate::active::numeric(plan, derive.ty)
        && plan.str(derive.name).starts_with("@argument:")
}

/// Each region is a frame, including branches that bind no row index.
pub(crate) fn indexed(plan: &Plan) -> bool {
    *plan.facts.indexed.get_or_init(|| {
        let bindings = plan.bindings.iter().map(|b| b.expr);
        let regions = plan.regions.iter().flat_map(|r| [r.subject, r.key]);
        let handlers = plan
            .handlers
            .iter()
            .flat_map(|h| crate::active::handler_codes(plan, &h));
        crate::active::walk(plan, bindings.chain(regions).chain(handlers).collect())
            .iter()
            .any(|i| i.op == Opcode::LoadIndex)
    })
}

pub(super) struct Navigation<'a> {
    pub(super) carried: u32,
    pub(super) hints: &'a mut BTreeSet<String>,
    pub(super) forwards: Option<bool>,
}

pub(crate) fn navigation_hints(
    plan: &Plan,
    code: Code,
    carried: u32,
    hints: &mut BTreeSet<String>,
) -> bool {
    let scope = Scope {
        alternatives: true,
        ..Scope::default()
    };
    let mut navigation = Navigation {
        carried,
        hints,
        forwards: None,
    };
    let mut errors = Vec::new();
    let result = lower_checked(
        plan,
        code,
        &scope,
        Some(&mut errors),
        &mut false,
        Some(&mut navigation),
    );
    result.is_ok() && errors.is_empty() && navigation.forwards == Some(true)
}

pub(super) fn hint_values(entry: &Entry, hints: &mut BTreeSet<String>) {
    if let Some((_, yes, no)) = entry.choice.as_deref() {
        hint_values(yes, hints);
        hint_values(no, hints);
    } else if let Some(address) = entry.value.as_ref().and_then(Value::as_str) {
        hints.insert(address.into());
    }
}

// Function arguments and lexical values are strict, kept values. A use inside
// a callback is repeated even when it occurs only once in the bytecode.
pub(super) fn reused(ops: &[exact_plan::bytecode::Instruction], id: usize) -> bool {
    let (mut depth, mut reads) = (0, 0);
    let mut callbacks = Vec::new();
    for i in ops {
        callbacks.retain(|end| *end > i.pc);
        match i.op {
            Opcode::BindLocal => depth += 1,
            Opcode::DropLocal if depth == 0 => break,
            Opcode::DropLocal => depth -= 1,
            Opcode::Map | Opcode::Filter => callbacks.push(i.args[0] as usize),
            Opcode::LoadLocal if i.args[0] as usize == id => {
                reads += 1;
                if reads > 1 || !callbacks.is_empty() {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

pub(crate) fn constant(plan: &Plan, code: Code, scope: &Scope) -> Option<Value> {
    let mut scope = scope.clone();
    scope.alternatives = true;
    scope.finite_items = true;
    let lowered = lower_checked(plan, code, &scope, None, &mut false, None).ok()?;
    lowered.value
}

pub(crate) fn id_text(plan: &Plan, code: Code, scope: &Scope) -> Option<super::IdText> {
    let mut scope = scope.clone();
    scope.alternatives = true;
    scope.prove_id_text = true;
    scope.string_choices = false;
    scope.finite_items = false;
    lower_checked(plan, code, &scope, None, &mut false, None)
        .ok()?
        .id_text()
}

impl Scope {
    pub(crate) fn frame_region(&self, depth: u64) -> Option<exact_plan::RegionsId> {
        self.frame(depth)?.3.map(exact_plan::RegionsId)
    }
    pub(crate) fn only_item_frame(&self, region: exact_plan::RegionsId) -> bool {
        self.shift == 0
            && self
                .frames
                .iter()
                .filter(|frame| frame.0.is_some())
                .map(|frame| frame.3)
                .eq([Some(region.0)])
    }
    pub(crate) fn in_region_scope(&self, region: exact_plan::RegionsId) -> bool {
        self.visible_frames()
            .iter()
            .any(|frame| frame.3 == Some(region.0))
    }
    pub(super) fn record_outer_item_read(&self, plan: &Plan, depth: u64) {
        if !plan.facts.flat_view.get() {
            return;
        }
        let Some(frame) = self.frame_region(depth) else {
            return;
        };
        plan.facts.outer_item_reads.borrow_mut().extend(
            self.frames
                .iter()
                .rev()
                .take(depth as usize + self.shift as usize)
                .filter_map(|child| Some((frame, exact_plan::RegionsId(child.3?)))),
        );
    }
    pub(crate) fn row_item(&self, plan: &Plan, depth: u64) -> Option<String> {
        self.record_outer_item_read(plan, depth);
        self.item(depth, self.uses_route_frames(plan))
    }
    pub(crate) fn item(&self, depth: u64, joined: bool) -> Option<String> {
        if joined && !self.fixed_fields {
            Some(format!("items[{}]", depth + u64::from(self.shift)))
        } else {
            self.frame(depth)?.0.clone()
        }
    }
}
