//! Plan-level capability predicates shared across build tools and `exact-core-link` (`P9`).

use exact_plan::{Plan, Value};

/// Whether `p` declares any active `backgroundMaterial`, `glassGroup`, `glassInteractive`,
/// `-exact-glass-tint`, or `buttonStyle` binding (`LLP 1053.000`, `LLP 1069.011`).
pub fn plan_uses_material(p: &Plan) -> bool {
    use exact_kernel_style::generated::{PropId, StyleId};
    use exact_plan::BindingKind;
    let is_active_material = |name: &str| exact_kernel_style::generated::material(name).is_some();
    let is_active_button_style =
        |name: &str| exact_kernel_style::generated::button_style(name).is_some();
    let is_active_glass_tint = |text: &str| {
        let t = text.trim();
        !t.is_empty()
            && !t.eq_ignore_ascii_case("none")
            && !t.eq_ignore_ascii_case("unset")
            && !t.eq_ignore_ascii_case("initial")
    };
    let is_literal_none = |b: &exact_plan::BindingsRow| {
        p.code(b.expr)
            == [
                exact_plan::Opcode::None as u8,
                exact_plan::Opcode::Return as u8,
            ]
    };
    let word_binding_active = |b: &exact_plan::BindingsRow, pred: fn(&str) -> bool| -> bool {
        if is_literal_none(b) {
            return false;
        }
        if let Some(val) = exact_core_plan::literal_value(p, b) {
            return val.as_str().is_some_and(pred);
        }
        let mut active = false;
        let closed = exact_core_plan::closed_words(p, b, |w| active |= pred(w));
        !closed || active
    };
    p.bindings.iter().any(|b| match b.kind {
        BindingKind::Prop => match PropId::from_wire(b.id) {
            Some(PropId::BackgroundMaterial) => word_binding_active(&b, is_active_material),
            Some(PropId::GlassGroup) => {
                if is_literal_none(&b) {
                    false
                } else {
                    match exact_core_plan::literal_value(p, &b) {
                        Some(Value::Number(n)) => n.is_finite(),
                        Some(_) => false,
                        None => true,
                    }
                }
            }
            Some(PropId::GlassInteractive) => {
                if is_literal_none(&b) {
                    false
                } else {
                    match exact_core_plan::literal_value(p, &b) {
                        Some(Value::Bool(v)) => v,
                        Some(_) => false,
                        None => true,
                    }
                }
            }
            Some(PropId::ButtonStyle) => word_binding_active(&b, is_active_button_style),
            _ => false,
        },
        BindingKind::Style => {
            b.id == StyleId::GlassTint as u16 && word_binding_active(&b, is_active_glass_tint)
        }
    })
}

/// UIKit can install field commands independently of app appearance.
pub fn plan_uses_field_commands(p: &Plan) -> bool {
    exact_core_plan::any_command(p, |name, _| matches!(name, "focus" | "blur"))
}

fn window_command(name: &str, argc: u64) -> bool {
    exact_core_plan::appkit_command(name) || (name == "focus" && argc == 0)
}

/// Only a bare focus() brings a window forward. Named focus targets a field.
pub fn plan_uses_window_commands(p: &Plan) -> bool {
    exact_core_plan::any_command(p, window_command)
}

/// Host commands share one ordered drain (LLP 1258.001 D3).
pub fn plan_uses_host_commands(p: &Plan) -> bool {
    exact_core_plan::any_command(p, |name, argc| {
        matches!(name, "setScheme" | "focus" | "blur") || window_command(name, argc)
    })
}

/// Whether `p` invokes `setScheme(...)`.
pub fn plan_uses_set_scheme(p: &Plan) -> bool {
    exact_core_plan::any_command(p, |name, _| name == "setScheme")
}

/// Whether `p` invokes `openWindow(...)`.
pub fn plan_uses_open_window(p: &Plan) -> bool {
    exact_core_plan::any_command(p, |name, _| name == "openWindow")
}

/// Whether `p` declares any `color-scheme` binding (`Table::ColourScope` scheme override).
pub fn plan_uses_color_scheme(p: &Plan) -> bool {
    let color_scheme = exact_kernel_style::StyleId::ColorScheme as u16;
    p.bindings
        .iter()
        .any(|b| b.kind == exact_plan::BindingKind::Style && b.id == color_scheme)
}

/// Whether `p` declares any `<dialog>`, `role="alertdialog"`, `popover`, `commandfor`,
/// `popovertarget`, or imperative `showModal`/`close` dialog commands (`P9`, `P11`).
pub fn plan_uses_dialogs(p: &Plan) -> bool {
    exact_core_plan::dialog_commands_required(p) || exact_core_plan::needs_dialogs(p)
}

/// Whether `p` declares any `Video` node (excluding `<audio>`, which carries `SemanticTag = "audio"`).
pub fn plan_uses_video(p: &Plan) -> bool {
    let video_type = exact_kernel_style::generated::NodeType::Video as u8;
    let semantic_tag = exact_kernel_style::generated::PropId::SemanticTag as u16;
    p.nodes.iter().any(|n| {
        if n.node_type != video_type {
            return false;
        }
        let is_audio = n.bindings.iter().any(|id| {
            let b = p.binding(id);
            b.kind == exact_plan::BindingKind::Prop
                && b.id == semantic_tag
                && exact_core_plan::direct(p.code(b.expr), exact_plan::Opcode::Str)
                    .is_some_and(|s| p.str(exact_plan::StrId(s)) == "audio")
        });
        !is_audio
    })
}

/// Whether `p` declares any `NativeView` node (app-owned or package-owned custom view).
pub fn plan_uses_native_views(p: &Plan) -> bool {
    let native_view = exact_kernel_style::generated::NodeType::NativeView as u8;
    p.nodes.iter().any(|n| n.node_type == native_view)
}

/// A text node can own inline runs directly or through a dynamic child site.
pub fn plan_uses_paragraphs(p: &Plan) -> bool {
    p.nodes
        .iter()
        .filter_map(|node| node.parent)
        .chain(p.regions.iter().filter_map(|region| region.parent))
        .chain(p.component_uses.iter().filter_map(|u| u.parent))
        .chain(p.component_slots.iter().filter_map(|slot| slot.parent))
        .any(|id| p.node(id).node_type == exact_kernel_style::generated::NodeType::Text as u8)
}

/// Whether `p` declares any active `-exact-scroll-edge-effect` binding (`LLP 1172.002` E7, `P9` opt-in).
pub fn plan_uses_scroll_edge(p: &Plan) -> bool {
    use exact_kernel_style::generated::{ScrollEdgeEffect, StyleId};
    use exact_plan::BindingKind;
    let is_active_effect = |text: &str| {
        ScrollEdgeEffect::from_name(text.trim()).is_some_and(|e| e != ScrollEdgeEffect::Automatic)
    };
    let is_literal_none = |b: &exact_plan::BindingsRow| {
        p.code(b.expr)
            == [
                exact_plan::Opcode::None as u8,
                exact_plan::Opcode::Return as u8,
            ]
    };
    p.bindings.iter().any(|b| {
        if b.kind != BindingKind::Style || b.id != StyleId::ScrollEdgeEffect as u16 {
            return false;
        }
        if is_literal_none(&b) {
            return false;
        }
        if let Some(val) = exact_core_plan::literal_value(p, &b) {
            return val.as_str().is_some_and(is_active_effect);
        }
        let mut active = false;
        let closed = exact_core_plan::closed_words(p, &b, |w| active |= is_active_effect(w));
        !closed || active
    })
}

/// Whether `p` declares pull-to-refresh (`refresh=` handler or `refreshing=` prop)
/// on any `<scroll>` (`ScrollView`) or `<list>` (`List`) node (`P9`).
pub fn plan_uses_refresh(p: &Plan) -> bool {
    p.nodes.iter().any(|n| {
        exact_core_plan::is_refresh_owner(n.node_type)
            && (n
                .handlers
                .iter()
                .any(|id| p.handler(id).event == exact_plan::EventKind::Refresh)
                || exact_core_plan::node_binds_refreshing(p, &n))
    })
}
