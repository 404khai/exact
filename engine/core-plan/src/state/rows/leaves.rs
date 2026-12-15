//! Update the fields of stationary leaf rows without replacing their frames.
//! Only the ordinary publisher touches the style cascade (LLP 1190 C9.2).
use super::*;
#[cfg(exact_core_no_std)]
#[allow(unused_imports)]
use crate::vocab::no_std_prelude::*;

pub(super) struct Refresh {
    fields: Vec<(Field, Option<Value>)>,
    reads: BTreeSet<usize>,
}

impl Rows {
    /// Prepare the complete candidate before the first write. If any field
    /// needs a new byte charge, all rows take the ordinary path together.
    pub(super) fn retained_styles(
        &self,
        forest: &Forest,
        p: &Plan,
        turn: &Turn<'_>,
        scope: &mut dyn Scope,
        previous: &Instances<Value>,
    ) -> Result<Option<Vec<Refresh>>, Failure> {
        let Some(mut plan) = forest.retained_styles(self.region, p) else {
            return Ok(None);
        };
        let mut updates = Vec::with_capacity(self.kept.len());
        for (index, kept) in self.kept.iter().enumerate() {
            let [slot] = kept.slots.as_slice() else {
                return Ok(None);
            };
            if !kept.nested.is_empty() {
                return Ok(None);
            }
            let mut fields = previous.fields(*slot).to_vec();
            let (ready, reads) = reading(scope, |scope| {
                plan.refresh(p, scope, &kept.item, index, &mut fields)
            })
            .map_err(|e| e.at(exact_core_eval::ReadSite::Region(self.region)))?;
            if !ready {
                return Ok(None);
            }
            updates.push(Refresh { fields, reads });
        }
        turn.table_work().count(|c| {
            c.bindings_run += (updates.len() * plan.bindings()) as u64;
            c.rows_visited += updates.len() as u64;
        });
        Ok(Some(updates))
    }

    pub(super) fn publish_styles(
        &self,
        updates: Vec<Refresh>,
        turn: &mut Turn<'_>,
        previous: &Instances<Value>,
        program: &Program<'_>,
        patch: &mut Patch,
    ) -> Result<(), Failure> {
        for (kept, update) in self.kept.iter().zip(updates) {
            exact_core::keyed::tree::publish_fields(
                turn,
                kept.slots[0],
                update.fields,
                previous,
                &mut patch.live,
                crate::held,
                program.publish,
            )?;
            if update.reads != kept.reads {
                let new = Kept {
                    reads: update.reads,
                    identity: kept.identity.clone(),
                    key: kept.key.clone(),
                    item: kept.item.clone(),
                    key_bytes: kept.key_bytes,
                    own: kept.own,
                    bytes: kept.bytes,
                    slots: kept.slots.clone(),
                    nested: Vec::new(),
                };
                patch.kept.push((kept.identity.clone(), Some(new)));
            }
        }
        Ok(())
    }
}

use crate::vocab::{NodeType, StyleId};
use exact_core::style_ir::StylePropId as P;
use exact_plan::{BindingKind, RegionKind, Stdlib};

type Position = (u32, i16, i16);

/// A clipped, passive layer can leave the solver's rectangles at their
/// original positions. All movement is relative to those same rectangles.
pub(super) struct Projection {
    bases: Vec<Position>,
    pub(super) offsets: Vec<Position>,
    pub(super) revision: u64,
}

fn constant_list(p: &Plan, subject: exact_plan::Code) -> bool {
    let body = p.code(subject);
    let bytes = crate::direct(body, Opcode::LoadDerive)
        .map(|d| p.code(p.derive(DerivesId(d)).body))
        .unwrap_or(body);
    let mut r = exact_plan::bytes::Reader::new(bytes);
    while let Ok((op, _)) = exact_core_eval::instruction(&mut r) {
        match op {
            Opcode::Number | Opcode::Str | Opcode::Neg | Opcode::Record | Opcode::List => (),
            Opcode::Return => return r.is_empty(),
            _ => return false,
        }
    }
    false
}

fn observes_geometry(p: &Plan) -> bool {
    let mut found = false;
    p.each_code(&mut |code| {
        let mut r = exact_plan::bytes::Reader::new(p.code(code));
        while !r.is_empty() && !found {
            let Ok((op, arg)) = exact_core_eval::instruction(&mut r) else {
                found = true;
                break;
            };
            found = op == Opcode::Call
                && matches!(
                    Stdlib::from_wire(arg[0] as u8),
                    Some(Stdlib::Frame | Stdlib::Measure | Stdlib::RangeFrame)
                );
        }
    });
    found
}

fn eligible(p: &Plan) -> Option<()> {
    let [region] = p.regions.as_slice() else {
        return None;
    };
    if region.kind != RegionKind::Each
        || region.arm.is_some()
        || region.arms.len != 1
        || !p.theme.is_empty()
        || !p.handlers.is_empty()
        || !p.component_uses.is_empty()
        || !p.resources.is_empty()
        || p.slots.len() != 1
        || p.timers.is_empty()
        || !constant_list(p, region.subject)
        || observes_geometry(p)
    {
        return None;
    }
    let parent = region.parent?;
    let mut container = [false; 3];
    let mut leaf = false;
    for (i, node) in p.nodes.iter().enumerate() {
        let child = node.arm.is_some();
        let owner = i == parent.0 as usize;
        if node.node_type != NodeType::View as u8
            || node.surface.is_some()
            || (child && (leaf || node.parent.is_some()))
        {
            return None;
        }
        leaf |= child;
        let mut absolute = false;
        let mut seen = BTreeSet::new();
        for b in node.bindings.iter().map(|id| p.binding(id)) {
            if b.kind != BindingKind::Style || !seen.insert(b.id) {
                return None;
            }
            let literal = || crate::literal_value(p, &b);
            let keyword = |k| literal().and_then(|v| v.as_str().map(|s| s == k)) == Some(true);
            let style = StyleId::from_bit(b.id.into())?;
            if child
                && !matches!(style, StyleId::Top | StyleId::Left)
                && !Forest::invariant(p.code(b.expr))
            {
                return None;
            }
            match style {
                StyleId::PositionType if child => absolute = keyword("absolute"),
                StyleId::PositionType if owner => container[0] = keyword("relative"),
                StyleId::OverflowX if owner => container[1] = keyword("hidden"),
                StyleId::OverflowY if owner => container[2] = keyword("hidden"),
                StyleId::Top | StyleId::Left if child && b.written => (),
                StyleId::Width | StyleId::Height if child => (),
                StyleId::Display | StyleId::FlexDirection | StyleId::Width | StyleId::Height
                    if !child =>
                {
                    literal()?;
                }
                StyleId::BackgroundColor
                | StyleId::BorderRadiusTopLeft
                | StyleId::BorderRadiusTopRight
                | StyleId::BorderRadiusBottomLeft
                | StyleId::BorderRadiusBottomRight => (),
                _ => return None,
            }
        }
        if child && !absolute {
            return None;
        }
    }
    (leaf && container == [true; 3]).then_some(())
}

fn position(fields: &[(Field, Option<Value>)]) -> Option<(i16, i16)> {
    let mut x = None;
    let mut y = None;
    let mut size = 0;
    for (field, value) in fields {
        if let Field::Style(prop, true) = *field {
            if prop == P::POSITION {
                continue;
            }
            let n = value.as_ref()?.as_number()?;
            match prop {
                P::LEFT | P::TOP if (n as i16) as f64 == n => {
                    if prop == P::LEFT {
                        x = Some(n as i16)
                    } else {
                        y = Some(n as i16)
                    }
                }
                P::WIDTH | P::HEIGHT if n > 0. && n <= i16::MAX as f64 => size += 1,
                _ => return None,
            }
        }
    }
    (size == 2).then_some((x?, y?))
}

impl<const DATA: bool, const SELECT: u32> Session<DATA, SELECT> {
    /// Offer the current placement to an effect-aware presenter after boot.
    pub fn project_positions(&mut self, name: impl Fn(SlotId) -> Option<u32>) -> Option<()> {
        eligible(&self.plan)?;
        let region = self.state.as_mut()?.region.as_mut()?;
        let rows = region.rows.as_mut()?.1.downcast_mut::<Rows>()?;
        let reads = &rows.kept.first()?.reads;
        if rows.projection.is_some() || rows.width != Some(1) || reads.len() != 1 || rows.duplicates
        {
            return None;
        }
        let mut bases = Vec::with_capacity(rows.kept.len());
        for k in &rows.kept {
            let [slot] = k.slots.as_slice() else {
                return None;
            };
            if !k.own || !k.nested.is_empty() || k.reads != *reads {
                return None;
            }
            let (x, y) = position(region.live.fields(*slot))?;
            bases.push((name(*slot)?, x, y));
        }
        rows.projection = Some(Box::new(Projection {
            bases,
            offsets: Vec::new(),
            revision: 0,
        }));
        Some(())
    }

    pub fn presentation_offsets(&self) -> Option<(u64, &[Position])> {
        let rows = self
            .state
            .as_ref()?
            .region
            .as_ref()?
            .rows
            .as_ref()?
            .1
            .downcast_ref::<Rows>()?;
        let p = rows.projection.as_deref()?;
        Some((p.revision, &p.offsets))
    }
}

impl Rows {
    pub(super) fn offsets(&self, updates: &[Refresh]) -> Option<Vec<Position>> {
        let projection = self.projection.as_ref()?;
        let mut offsets = Vec::with_capacity(updates.len());
        for ((row, update), &(id, x, y)) in self.kept.iter().zip(updates).zip(&projection.bases) {
            if row.reads != update.reads {
                return None;
            }
            let (left, top) = position(&update.fields)?;
            offsets.push((id, left.checked_sub(x)?, top.checked_sub(y)?));
        }
        Some(offsets)
    }
}
