//! Opt-in UIKit tactile press feedback + CSS keyframe animation host wiring (`P9`).

use std::fs;
use std::path::{Path, PathBuf};

pub(super) const MOTION_HOOKS: &str =
    "@MainActor @inline(__always) func syncMotionApplyHook(_ view: SessionView, _ touched: Set<UInt32>) { view.syncMotionApply(touched) }\n\
     @MainActor @inline(__always) func restoreExitOrderHook(_ view: SessionView) { MotionHost.attached(to: view)?.restoreExitOrder() }\n\
     @MainActor @inline(__always) func reapplyMotionTransformsHook(_ view: SessionView, _ revision: SceneRevision) { view.reapplyMotionTransforms(revision) }\n\
     @MainActor @inline(__always) func prepareExitMotionHook(_ view: SessionView, _ id: UInt32) { view.prepareExitMotion(id) }\n\
     @MainActor @inline(__always) func retireMotionHook(_ view: SessionView, _ id: UInt32) { view.retireMotion(id) }\n\
     @MainActor @inline(__always) func resetRecycledMotion(_ view: SessionView, _ id: UInt32, _ child: UIView) { view.resetRecycledMotionView(id, child) }\n\
     @MainActor @inline(__always) func resetPooledLayerMotion(_ view: SessionView, _ layer: CALayer) { view.resetPooledMotionLayer(layer) }\n\
     @MainActor @inline(__always) func refreshMotionAppearanceHook(_ view: SessionView) { view.refreshMotionAppearance() }\n\
     @MainActor @inline(__always) func closeMotionHost(_ view: SessionView) { view.detachMotionHost() }\n";

pub(super) fn select_visual_hosts(
    plan: &exact_plan::Plan,
    canvas: bool,
    resident: bool,
    dynamic_core: bool,
    sources: &mut Vec<PathBuf>,
) -> (bool, bool, bool, bool) {
    let box_shadow = !canvas && (resident || exact_core_link::plan_uses_box_shadow(plan));
    if box_shadow {
        sources.push(crate::root().join("apple/shadow/BoxShadowHost.swift"));
    }
    let uses_transform = exact_core_link::plan_uses_translate(plan);
    let transform = !canvas && (resident || uses_transform);
    if transform {
        sources.push(crate::root().join("apple/transform/TransformHost.swift"));
    }
    let uses_motion = exact_core_link::plan_uses_press_feedback(plan)
        || exact_core_link::plan_uses_animations(plan);
    let motion = !canvas && (resident || dynamic_core || uses_motion);
    if motion {
        sources.push(crate::root().join("apple/motion/MotionHost.swift"));
        sources.push(crate::root().join("apple/motion/MotionKeyframes.swift"));
    }
    (box_shadow, transform, uses_transform, motion)
}

pub(super) fn emit_wire_sources(
    out: &Path,
    tier2: bool,
    box_shadow: bool,
    motion: bool,
    sources: &mut Vec<PathBuf>,
) -> crate::Result<()> {
    if tier2 {
        fs::write(out.join("ExglWire.swift"), exact_scene::EXGL_SWIFT)
            .map_err(|e| e.to_string())?;
        sources.push(out.join("ExglWire.swift"));
    }
    if box_shadow {
        fs::write(out.join("ShadowWire.swift"), exact_scene::SHADOW_SWIFT)
            .map_err(|e| e.to_string())?;
        sources.push(out.join("ShadowWire.swift"));
    }
    if motion {
        fs::write(out.join("MotionWire.swift"), exact_scene::MOTION_SWIFT)
            .map_err(|e| e.to_string())?;
        sources.push(out.join("MotionWire.swift"));
    }
    Ok(())
}
