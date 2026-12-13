use crate::plan::Plan;
use exact_diag::Diagnostic;
use exact_kernel_style::{PropId, StyleId};
use exact_motion::{Property, SpringConfig, TimingFunction, TransitionProperty, Transitions};
use exact_plan::{BindingKind, EventKind, NodesId, Opcode};
use std::path::Path;
use std::{collections::BTreeMap, fmt::Write};

pub(crate) fn releases(plan: &Plan) -> bool {
    plan.view_handlers()
        .any(|handler| handler.event == EventKind::Heightrelease)
}

pub(crate) fn admit(
    plan: &Plan,
    map: &contract::SourceMap,
    app: &Path,
    snapshot: bool,
) -> Result<bool, Box<Diagnostic>> {
    checked(plan).as_ref().map_err(Clone::clone)
        .and_then(|drags| match drags.targets.first_key_value() {
            Some((&site, _)) if snapshot => Err((
                NodesId(site),
                "heightrelease needs a live document. Publish the sheet on a live route.".into(),
            )),
            present => Ok(present.is_some()),
        })
        .map_err(|(site, message)| {
            let range = crate::provenance::range(map, site.0 as usize, app);
            let mut error = crate::diagnostic::refusal(
                crate::diagnostic::STATIC,
                message,
                "Bind the target’s inline height to numeric state. Omit the transition or write a quoted literal.",
            );
            match range {
                Ok(range) => error.range = Some(range),
                Err(why) => error.message.push_str(&format!(" {why}")),
            }
            Box::new(error)
        })
}

#[derive(Default)]
pub(crate) struct HeightDrags {
    targets: BTreeMap<u32, Transitions>,
    handles: BTreeMap<u32, u32>,
}

type Refusal = (NodesId, String);
pub(crate) type Checked = Result<HeightDrags, Refusal>;

fn checked<'a>(plan: &'a Plan<'_>) -> &'a Checked {
    plan.facts.height_drag.get_or_init(|| shape(plan))
}

fn shape(plan: &Plan) -> Checked {
    use crate::projection::props;
    let mut selected = HeightDrags::default();
    if !releases(plan)
        && !plan
            .view_bindings()
            .any(|b| b.kind == BindingKind::Prop && b.id == PropId::HeightDragFor as u16)
    {
        return Ok(selected);
    }
    for (site, node) in plan.view_nodes() {
        if !crate::regions::included(plan, node.parent, node.arm)
            || crate::bindings::dead_length_site(plan, &node)
        {
            continue;
        }
        let handle = NodesId(site as u32);
        let release = node
            .handlers
            .iter()
            .any(|id| plan.handler(id).event == EventKind::Heightrelease);
        let property = props::binding(plan, site, PropId::HeightDragFor);
        if release && property.is_none() && crate::motion::node_has_gesture(plan, site) {
            continue;
        }
        let binding = match (release, property) {
            (true, Some(binding)) => binding,
            (false, None) => continue,
            (true, None) => return Err((handle, "heightrelease needs heightDragFor on the same handle. Add the target's quoted id.".into())),
            (false, Some(_)) => return Err((handle, "heightDragFor needs heightrelease on the same handle. Add an action that takes height and velocity.".into())),
        };
        let name = literal(plan, binding.expr).ok_or_else(|| {
            (
                handle,
                "heightDragFor must be a literal. Write the target's quoted id on the handle."
                    .into(),
            )
        })?;
        let mut targets = ancestors(plan, handle).filter(|id| {
            props::binding(plan, id.0 as usize, PropId::Id).and_then(|b| literal(plan, b.expr))
                == Some(name)
        });
        let target = targets.next().filter(|_| targets.next().is_none()).ok_or_else(|| (
            handle,
            "heightDragFor must name a strict ancestor with a literal id. Move the handle inside its target and write the same quoted id on both nodes.".into(),
        ))?;
        selected.handles.insert(handle.0, target.0);
        let std::collections::btree_map::Entry::Vacant(slot) = selected.targets.entry(target.0)
        else {
            continue;
        };
        let transition = crate::mode::style(plan, &plan.node(target), StyleId::Transition)
            .map_or(Some("none"), |b| literal(plan, b.expr))
            .ok_or_else(|| (
                target,
                "Height drag target transition must be constant. Write the transition as a quoted literal on the target.".into(),
            ))?;
        let transition = Transitions::parse(transition).map_err(|error| (
            target,
            format!("Height drag transition {transition:?} is invalid ({error}). Write a quoted CSS transition."),
        ))?;
        validate(plan, target, &transition)?;
        slot.insert(transition);
    }
    Ok(selected)
}

fn literal<'a>(plan: &'a Plan, code: exact_plan::Code) -> Option<&'a str> {
    let mut ops = exact_plan::bytecode::instructions(plan.code(code));
    let value = ops.next()?.ok()?;
    let end = ops.next()?.ok()?;
    (value.op == Opcode::Str && end.op == Opcode::Return && ops.next().is_none())
        .then(|| plan.str(exact_plan::StrId(value.args[0] as u32)))
}

fn validate(plan: &Plan, target: NodesId, transition: &Transitions) -> Result<(), Refusal> {
    let node = plan.node(target);
    if crate::mode::style(plan, &node, StyleId::Height).is_none_or(|binding| {
        !binding.written || !crate::bindings::stops::binds_numeric_state(plan, binding.expr)
    }) {
        return Err((
            target,
            "Height drag target height must be an inline number bound to state. Write height=sheetPx using numeric state on the target.".into(),
        ));
    }
    for row in &transition.0 {
        let property = css_property(row.property).map_err(|why| {
            (
                target,
                format!("Height drag transition {why}. Use a property the web publisher prints, such as height."),
            )
        })?;
        if let TimingFunction::Spring(config) = row.timing {
            if spring_segments(config).1 > MAX_SEGMENTS {
                return Err((
                    target,
                    format!("Height drag transition spring on {property} exceeds {MAX_SEGMENTS} CSS segments. Use a slower spring."),
                ));
            }
        }
    }
    Ok(())
}

fn ancestors<'a>(plan: &'a Plan, handle: NodesId) -> impl Iterator<Item = NodesId> + 'a {
    std::iter::successors(parent(plan, handle), |id| parent(plan, *id))
}

fn parent(plan: &Plan, id: NodesId) -> Option<NodesId> {
    let node = plan.node(id);
    crate::bindings::containing_node(plan, node.parent, node.arm)
}

pub(crate) fn selected<'a>(plan: &'a Plan<'_>) -> Option<&'a HeightDrags> {
    checked(plan)
        .as_ref()
        .ok()
        .filter(|drags| !drags.targets.is_empty())
}

pub(crate) fn attributes(plan: &Plan, site: NodesId, mut emit: impl FnMut(&str, u32)) {
    if let Some(shape) = selected(plan) {
        if shape.targets.contains_key(&site.0) {
            emit("data-exact-height-target", site.0);
        }
        if let Some(&target) = shape.handles.get(&site.0) {
            emit("data-exact-height-for", target);
        }
    }
}

impl HeightDrags {
    pub(crate) fn style(&self) -> Result<String, String> {
        let mut css = String::from(":where([data-exact-height-handle]){touch-action:pan-x pinch-zoom}[data-exact-hold-height]{transition:height 0s!important}");
        for (target, transitions) in &self.targets {
            let mut others = String::new();
            for row in &transitions.0 {
                if row.property != TransitionProperty::Property(Property::Height) {
                    append_transition(&mut others, row)?;
                }
            }
            if !others.is_empty() {
                write!(css, r#"[data-exact-height-target="{target}"][data-exact-hold-height]{{transition:{others},height 0s!important}}"#).unwrap();
            }
        }
        Ok(css)
    }

    pub(crate) fn script(&self, out: &mut String) {
        let mut configs = Vec::new();
        for (target, transitions) in &self.targets {
            if let Some(height) = transitions.matching(Property::Height) {
                if let TimingFunction::Spring(config) = height.timing {
                    configs.push(format!(
                        "{target}:[{},{},{},{}]",
                        config.stiffness, config.damping, config.mass, height.delay
                    ));
                }
            }
        }
        if configs.is_empty() {
            return;
        }
        use exact_motion::spring::{MAX_DURATION, REST_THRESHOLD, SAMPLE_RATE};
        let limit = (MAX_DURATION * SAMPLE_RATE) as u32;
        write!(
            out,
            "const heightSpringRate={SAMPLE_RATE},heightSpringLimit={limit},heightSpringRest={REST_THRESHOLD},heightSpringConfigs={{{}}};",
            configs.join(",")
        )
        .unwrap();
        out.push_str(include_str!("height-drag-spring.js"));
    }
}

pub(crate) fn transition_css(transitions: &Transitions, plan: &Plan) -> Result<String, String> {
    plan.facts.transition_css.set(true);
    if transitions.0.is_empty() {
        return Ok("none".into());
    }
    let mut css = String::new();
    for row in &transitions.0 {
        append_transition(&mut css, row)?;
    }
    Ok(css)
}

fn append_transition(css: &mut String, row: &exact_motion::Transition) -> Result<(), String> {
    use exact_motion::animation::easing_css;
    let property = css_property(row.property).map_err(|why| format!("style transition {why}"))?;
    let (duration, easing) = match &row.timing {
        TimingFunction::Easing(easing) => (row.duration, easing_css(easing)),
        TimingFunction::Spring(config) => resting_spring(*config).ok_or_else(|| {
            format!("style transition spring on {property} exceeds {MAX_SEGMENTS} CSS segments; use a slower spring")
        })?,
    };
    if !css.is_empty() {
        css.push(',');
    }
    write!(css, "{property} {duration}s {easing} {}s", row.delay).unwrap();
    Ok(())
}

fn css_property(property: TransitionProperty) -> Result<&'static str, String> {
    use crate::projection::styles::STYLES;
    let name = property.css_name();
    let printed = match property {
        TransitionProperty::Property(Property::TintColor) => {
            // Symbols and text use the computed colour as their ink.
            return Ok(crate::projection::styles::css_name(StyleId::TintColor));
        }
        TransitionProperty::Property(Property::Layout | Property::ShadowColor)
        | TransitionProperty::All => false,
        TransitionProperty::BorderColor => true,
        TransitionProperty::Property(_) => STYLES.iter().any(|&(_, css, _)| css == name),
    };
    if printed {
        Ok(name)
    } else {
        Err(format!(
            "property {name:?} needs a single projected animatable CSS property"
        ))
    }
}

const MAX_SEGMENTS: usize = 8192;

fn spring_segments(config: SpringConfig) -> (f64, usize) {
    let duration = config.settle_time(1.0, 0.0);
    let omega_squared = config.stiffness / config.mass;
    let friction = config.damping / config.mass;
    // From unit displacement, the nonincreasing energy bounds |x| by 1
    // and |x'| by omega. Linear interpolation errs by at most h² max|x''|/8.
    let acceleration = omega_squared + friction * omega_squared.sqrt();
    let segments = (duration * (acceleration / (8.0 * (0.49 / 400.0))).sqrt())
        .ceil()
        .max(1.0) as usize;
    (duration, segments)
}

fn resting_spring(config: SpringConfig) -> Option<(f64, String)> {
    let (duration, segments) = spring_segments(config);
    if segments > MAX_SEGMENTS {
        return None;
    }
    // CSS distributes unspecified positions evenly between 0% and 100%.
    // Six decimals contribute at most 0.0002px to a 400px interpolation.
    let mut curve = String::from("linear(0");
    for index in 1..=segments {
        let t = duration * index as f64 / segments as f64;
        let progress = 1.0 - config.sample(1.0, 0.0, t).displacement;
        write!(curve, ",{progress:.6}").unwrap();
    }
    // Duplicate the last input so the solver's snap takes effect at duration.
    curve.push_str(" 100%,1 100%)");
    Some((duration, curve))
}
