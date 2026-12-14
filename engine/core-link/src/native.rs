use super::{emit_for, AdmissionHost};
use exact_plan::Plan;

/// Emit product-scoped links for a target native archive whose `exact_native` /
/// `exact_scene_admission` cfgs are known at build time (independent of the host tool's cfgs).
pub fn emit_native(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
) -> Result<String, String> {
    emit_native_with_colours(p, with_images, tier2, native, scene_admission, false)
}

/// Like [`emit_native`], optionally forcing literal-colour admission (`literal_colours = true`)
/// for target archives compiled with `--cfg exact_no_scene_colours` (`LLP 1252` D2.2).
pub fn emit_native_with_colours(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
    literal_colours: bool,
) -> Result<String, String> {
    let native_cfg = native.then_some(NativeTarget {
        scene_admission: Some(scene_admission),
        host: AdmissionHost::Portable,
    });
    emit_for(p, false, with_images, tier2, native_cfg, literal_colours).map(|(src, _)| src)
}

#[derive(Clone, Copy)]
pub(super) struct NativeTarget {
    pub scene_admission: Option<bool>,
    pub host: AdmissionHost,
}

/// Select UIKit presentation policies without changing admission for other native hosts.
pub fn emit_uikit(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
) -> Result<String, String> {
    let target = Some(NativeTarget {
        scene_admission: native.then_some(scene_admission),
        host: AdmissionHost::UIKit,
    });
    emit_for(p, false, with_images, tier2, target, true).map(|(src, _)| src)
}

/// Emit links with the command vocabulary and literal colours of the Mac archive.
pub fn emit_appkit(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
) -> Result<String, String> {
    let target = native.then_some(NativeTarget {
        scene_admission: Some(scene_admission),
        host: AdmissionHost::AppKit,
    });
    emit_for(p, false, with_images, tier2, target, true).map(|(src, _)| src)
}

/// Check that the selected native target can present every admitted style and control.
pub(super) fn require_presenters(
    p: &Plan,
    native_target: Option<NativeTarget>,
) -> Result<(), String> {
    let scene = native_target.and_then(|target| target.scene_admission);
    if scene.is_none() && exact_core_plan::uses_text_selection(p) {
        return Err("selectable paragraphs require a native Apple text presenter".into());
    }
    if scene.is_none() && super::plan_uses_gradient(p) {
        return Err("linear backgrounds require a native LinearGradient presenter".into());
    }
    // The metric column alone cannot supply a transform presenter.
    let canvas = native_target.is_some_and(|target| target.host == AdmissionHost::AndroidCanvas);
    let apple_scene = scene.is_some()
        && native_target.is_some_and(|target| {
            matches!(target.host, AdmissionHost::UIKit | AdmissionHost::AppKit)
        });
    if !apple_scene
        && !canvas
        && p.bindings
            .iter()
            .any(|b| exact_core_plan::presentation::rotates(&b))
    {
        return Err("Select the native UIKit transform presenter, use a literal z rotation on AppKit or an Android canvas leaf, or remove `rotate`.".into());
    }
    if native_target.is_none() || canvas {
        if super::plan_uses_refresh(p) {
            return Err(
                "pull-to-refresh (`refresh=` / `refreshing=`) requires a native Table::Refresh presenter"
                    .into(),
            );
        }
        if super::plan_uses_press_feedback(p) {
            return Err(
                "press feedback (`-exact-press-opacity` / `:active` press styles) requires a native target with `Table::PressFeedback`; fix: target iOS or remove press-feedback styles"
                    .into(),
            );
        }
        if super::plan_uses_animations(p) {
            return Err(
                "CSS keyframe animations (`animation` / `-exact-exit-animation`) require a native target with `Table::KeyframeAnim`; fix: target iOS or remove animation declarations"
                    .into(),
            );
        }
    }
    Ok(())
}
