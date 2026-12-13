//! Literal UIKit policies are resolved once per plan. Dynamic scale, opacity and
//! dimensions continue to come from the mounted row, including in keyed lists.
use crate::sites::{enclosing, literal_prop};
use exact_motion::{Easing, Property, TimingFunction, Transition, TransitionProperty, Transitions};
use exact_plan::{BindingKind, BindingsRow, EventKind, NodesId, Opcode, Plan, StrId};
use exact_scene::TransitionTiming;
use exact_schema::{PropId, StyleId};
use std::collections::BTreeMap;

/// Active policies, sorted by declaration, including drag handles and their targets.
pub type Policies = Box<[(u32, Presentation)]>;

#[derive(Debug, Default, Clone, Copy)]
pub struct Presentation {
    pub continuous: bool,
    pub rotation: Option<([f32; 3], f32)>,
    /// 0 = default, 1 = none, 2 = pan-x, 3 = pan-y.
    pub touch: u32,
    /// Bits 0..3 select scale, opacity, translate and height respectively.
    pub transitions: u32,
    pub timing: [TransitionTiming; 4],
    /// Bit 4 governs the box independently of CSS property transitions.
    pub layout: TransitionTiming,
    /// A handle carries the distance to its ancestor, never a global id.
    pub depth: u32,
    pub photo: bool,
    pub target: bool,
}

pub fn selects(b: &BindingsRow) -> bool {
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
                    | StyleId::Rotate
                    | StyleId::RotateAxis
            )
        ),
    }
}

impl Presentation {
    /// The gesture presenter owns an affine transform and accepts rotation around z.
    pub fn planar_rotation(self) -> Option<f32> {
        let ([x, y, z], angle) = self.rotation?;
        if x != 0. || y != 0. {
            return None;
        }
        Some(if z < 0. { -angle } else { angle })
    }

    pub fn styled(self) -> bool {
        self.rotation.is_some_and(|(_, degrees)| degrees != 0.)
            || self.continuous
            || self.touch != 0
            || self.transitions != 0
            || self.target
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
        if matches!(id, StyleId::Rotate | StyleId::RotateAxis) {
            let rotation = match crate::code::Scan::default()
                .literal(plan.code(b.expr))
                .ok()?
            {
                crate::code::Value::Str(id) => exact_schema::rotation::parse(plan.str(id))?,
                crate::code::Value::Number(n) if (n as f32).is_finite() => ([0., 0., 1.], n as f32),
                _ => return None,
            };
            self.rotation = Some(rotation);
            return Some(());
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

pub fn carries(plan: &Plan, binding: &BindingsRow) -> bool {
    binding.kind == BindingKind::Style
        && (binding.id == StyleId::Scale as u16
            || (selects(binding) && Presentation::default().style(plan, binding).is_some()))
}

/// A gesture node uses its gesture row for transforms. Its affine matrix has no x or y axis rotation.
pub fn carries_on_gesture(plan: &Plan, binding: &BindingsRow) -> bool {
    let mut policy = Presentation::default();
    policy.style(plan, binding).is_some() && policy.planar_rotation().is_some()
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
            .filter(selects)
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
        if row.styled() || row.depth != 0 {
            let entry = rows.entry(i as u32).or_default();
            row.target = entry.target;
            *entry = row;
        }
    }
    rows.into_iter().collect()
}
