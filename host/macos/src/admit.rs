//! Pure shared macOS target admission check (`LLP 1258.003` D4.2/D4.3, `P11`).
//!
//! Invoked by both `exact build macos` (`build_app`) and `exact check macos` so target-specific
//! refusals share one single source of truth without spawning `cargo` or `swiftc`.

use crate::{build::select_for_plan, MacosAppConfig};
pub use exact_apple_tool::admit::format_refusal_guidance;
use exact_plan::Plan;
use std::path::Path;

/// One structured macOS target admission refusal with actionable guidance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacosAdmissionRefusal {
    pub key: Option<String>,
    pub message: String,
    pub guidance: Option<String>,
}

/// Returns structured refusals for motion features not yet presented by the macOS AppKit host.
pub(crate) fn motion_refusals(plan: &Plan) -> Vec<MacosAdmissionRefusal> {
    let mut out = Vec::new();
    if exact_core_link::plan_uses_press_feedback(plan) {
        out.push(MacosAdmissionRefusal {
            key: Some("host.macos.press-feedback".into()),
            message:
                "macOS native host does not yet present tactile press feedback (`Table::PressFeedback`)"
                    .into(),
            guidance: Some(
                "remove press-feedback styles (`-exact-press-opacity` / `:active` scale/opacity/background) or target iOS"
                    .into(),
            ),
        });
    }
    if exact_core_link::plan_uses_animations(plan) {
        out.push(MacosAdmissionRefusal {
            key: Some("host.macos.keyframe-animations".into()),
            message:
                "macOS native host does not yet present CSS keyframe animations (`Table::KeyframeAnim`)"
                    .into(),
            guidance: Some(
                "remove `animation` / `-exact-exit-animation` declarations or target iOS".into(),
            ),
        });
    }
    out
}

pub(crate) fn refuse_unsupported_motion(plan: &Plan) -> Result<(), String> {
    let refusals = motion_refusals(plan);
    if refusals.is_empty() {
        return Ok(());
    }
    Err(refusals
        .into_iter()
        .map(|r| match r.guidance {
            Some(hint) => format!("{}; fix: {hint}", r.message),
            None => r.message,
        })
        .collect::<Vec<_>>()
        .join("; "))
}

/// Checks whether `plan` at `app_dir` is admitted for native macOS without invoking Cargo or Swift.
pub fn admit_plan(
    plan: &Plan,
    app_dir: &Path,
    is_origin: bool,
) -> Result<(), Vec<MacosAdmissionRefusal>> {
    let mut refusals = Vec::new();
    if app_dir.join("app.ts").is_file() {
        refusals.push(MacosAdmissionRefusal {
            key: Some("host.macos.app-ts".into()),
            message: "macOS native host does not yet link app.ts (ibex3)".into(),
            guidance: Some("remove app.ts or target web/iOS".into()),
        });
    }
    let motion = motion_refusals(plan);
    let has_motion_refusal = !motion.is_empty();
    refusals.extend(motion);
    if !is_origin {
        let config = MacosAppConfig::load(app_dir).unwrap_or_else(|_| {
            MacosAppConfig::defaults_for(
                app_dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("exact-app"),
            )
        });
        let selected = select_for_plan(plan, &config, false);
        if let Err(err) = exact_core_link::emit_native_with_colours(
            plan,
            selected.archive_plan.images,
            selected.archive_plan.tier2,
            selected.native_hints || has_motion_refusal,
            selected.scene_admission,
            true,
        ) {
            let raw = err.to_string();
            let (key, guidance) = format_refusal_guidance(&raw);
            let message = match &guidance {
                Some(hint) => {
                    format!("exact-core-link did not admit plan whole: {raw}; fix: {hint}")
                }
                None => format!("exact-core-link did not admit plan whole: {raw}"),
            };
            refusals.push(MacosAdmissionRefusal {
                key,
                message,
                guidance,
            });
        }
    }
    if refusals.is_empty() {
        Ok(())
    } else {
        Err(refusals)
    }
}
