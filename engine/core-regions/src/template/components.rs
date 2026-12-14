//! Component argument capture and entry shared by ordinary and tabbed renders.
use super::*;

/// The frame holds the component's values. Only the outlet needs its caller's children.
pub struct ComponentScope {
    pub captured: bool,
    pub lazy: bool,
    pub slot_arm: Option<exact_plan::ArmsId>,
}

pub fn component_scope(p: &Plan, id: exact_plan::ComponentUsesId) -> ComponentScope {
    let caller = p.component_use(id);
    call_scope(caller, p.use_frame(id), || {
        p.def_frame(caller.def).is_some()
    })
}

/// Classify all calls in plan order without searching both frame tables per call.
pub fn component_scopes(
    p: &Plan,
) -> impl Iterator<Item = (&exact_plan::ComponentUsesRow, ComponentScope)> {
    let mut defs = vec![false; p.component_defs.len()];
    for frame in &p.component_def_frames {
        defs[frame.def.0 as usize] = true;
    }
    let frames = use_frames(p);
    p.component_uses.iter().enumerate().map(move |(i, caller)| {
        let scope = call_scope(caller, frames.get(i).copied().flatten(), || {
            defs[caller.def.0 as usize]
        });
        (caller, scope)
    })
}

pub(super) fn use_frames(p: &Plan) -> Vec<Option<&exact_plan::ComponentUseFramesRow>> {
    let mut uses = Vec::new();
    if !p.component_use_frames.is_empty() {
        uses.resize(p.component_uses.len(), None);
        // Plan::use_frame takes the first matching row.
        for frame in p.component_use_frames.iter().rev() {
            uses[frame.use_id.0 as usize] = Some(frame);
        }
    }
    uses
}

/// Only the first frame of a call can supply its children.
pub fn component_fills(
    p: &Plan,
) -> impl Iterator<Item = (&exact_plan::ComponentUsesRow, exact_plan::ArmsId)> {
    let frames = if p.component_use_frames.iter().any(|f| f.slot_arm.is_some()) {
        use_frames(p)
    } else {
        Vec::new()
    };
    frames
        .into_iter()
        .flatten()
        .filter_map(move |frame| Some((p.component_use(frame.use_id), frame.slot_arm?)))
}

fn call_scope(
    caller: &exact_plan::ComponentUsesRow,
    frame: Option<&exact_plan::ComponentUseFramesRow>,
    def_framed: impl FnOnce() -> bool,
) -> ComponentScope {
    let captured = frame.is_some() || def_framed();
    let slot_arm = frame.and_then(|f| f.slot_arm);
    ComponentScope {
        captured,
        lazy: !captured && caller.args.len != 0,
        slot_arm,
    }
}

/// Lowered once per call site and shared by the frames a window keeps.
pub struct Call {
    scope: ComponentScope,
    start: u32,
    args: Vec<Body>,
}

pub(super) fn lower_calls(p: &Plan, lower: Lower) -> Result<Vec<Rc<Call>>, String> {
    component_scopes(p)
        .map(|(u, scope)| {
            let args = u
                .args
                .iter()
                .map(|id| lower(p.code(p.arg(id).expr)))
                .collect::<Result<_, _>>()?;
            Ok(Rc::new(Call {
                scope,
                start: p.component_def(u.def).props.start,
                args,
            }))
        })
        .collect()
}

impl Call {
    pub(super) fn frame<'a>(
        &'a self,
        region: u32,
        context: &Context<Value>,
        outer: &'a mut dyn Scope,
        track_owned: bool,
    ) -> crate::ComponentFrame<'a> {
        crate::ComponentFrame {
            carrier_region: region,
            props_start: self.start,
            args: &self.args,
            cache: vec![None; self.args.len()],
            context: context.clone(),
            initializing: Default::default(),
            outer,
            track_owned,
        }
    }
}

impl Forest {
    pub(super) fn enter_component<'a>(
        &'a self,
        p: &Plan,
        (id, path, slots): (u32, &str, ScopePath<'a>),
        caller: CallerScope<'a>,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        live: &mut Instances<Value>,
    ) -> Result<ComponentCall<'a>, Trap> {
        let use_id = exact_plan::ComponentUsesId(id);
        let u = p.component_use(use_id);
        let def = p.component_def(u.def);
        let path = address(path, &format!("u{id}"));
        let call = &self.calls[id as usize];
        let scope = &call.scope;
        let args = &call.args;
        let mut frame = call.frame(
            p.arm(def.arm).region.0,
            caller.context,
            caller.base,
            caller.track_owned,
        );
        // Handlers and slot fills need the caller's argument values even
        // when the frame that evaluated them is no longer on the stack.
        if scope.captured {
            let mut props = Vec::with_capacity(args.len());
            for (body, cached) in args.iter().zip(&mut frame.cache) {
                let value = run(body, p, frame.outer)?;
                *cached = Some(value.clone());
                props.push(value);
            }
            frame.context = live.enter_component(
                previous,
                writes,
                caller.context,
                path.clone(),
                frame.carrier_region,
                id,
                def.props.start,
                props.into(),
                || {
                    for (slot, body) in &self.initializers[def.arm.0 as usize] {
                        let value = run(body, p, &mut frame)?;
                        let ty = p.slot(*slot).ty;
                        if !value.conforms(p, ty) {
                            return Err(Trap::SlotValue {
                                slot: slot.0 as usize,
                                typed: value.typed(p, ty),
                            });
                        }
                        frame.initializing.insert(slot.0, value);
                    }
                    Ok(core::mem::take(&mut frame.initializing))
                },
            )?;
        }
        let link = ComponentLink {
            frame: Link {
                frame: Enclosing {
                    region: frame.carrier_region,
                    value: None,
                    index: None,
                    context: frame.context.clone(),
                    lazy: scope.lazy.then(|| call.clone()),
                },
                up: slots.chain,
            },
            call: (scope.lazy || scope.slot_arm.is_some()).then_some(SlotLink {
                def: u.def.0,
                use_id,
                slot_arm: scope.slot_arm.map(|a| a.0),
                context: caller.context,
                caller: slots,
            }),
        };
        Ok(ComponentCall {
            body: Group::Arm(def.arm.0),
            path,
            frame,
            link,
        })
    }
}
