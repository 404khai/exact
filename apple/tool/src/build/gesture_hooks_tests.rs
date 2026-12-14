use super::SwiftHooks;

#[test]
fn new_paint_inherits_a_transform_only_in_products_with_both_layers() {
    for (transform, gestures, motion) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        for appearance in [false, true] {
            let mut links = String::new();
            SwiftHooks {
                appearance,
                transform,
                gestures,
                motion,
                ..SwiftHooks::default()
            }
            .emit(&mut links);
            assert_eq!(
                links.contains("func presentsTransforms("),
                appearance && (transform || gestures || motion)
            );
        }
    }
}

#[test]
fn a_gesture_takes_the_box_transform_before_its_first_sample() {
    let bridge = include_str!("../../../swift/GestureBridge.swift");
    let (attach, _) = bridge
        .split_once("let bridge = ExactGestureBridge(")
        .unwrap();
    let (_, seed) = attach.rsplit_once("let raw = sessionHost?.raw").unwrap();
    assert!(seed.contains("[(tx, ty), (scale, 0), (rotate, 0), (opacity, 0)]"));
    assert!(seed.contains("exact_gesture_observe_style("));
    for transform in [false, true] {
        let mut links = String::new();
        SwiftHooks {
            gestures: true,
            transform,
            ..SwiftHooks::default()
        }
        .emit(&mut links);
        let face = links.split_once("func gestureFace(").unwrap().1;
        let (before, _) = face.split_once("ExactGestureBridge.sync(").unwrap();
        assert_eq!(
            before.contains("TransformHost.attached(to: self)?.release(id)"),
            transform
        );
    }
}

#[test]
fn gesture_samples_and_press_scale_link_only_together() {
    for (gestures, motion) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut links = String::new();
        SwiftHooks {
            gestures,
            motion,
            ..SwiftHooks::default()
        }
        .emit(&mut links);
        assert_eq!(links.contains("func gestureMotionPose("), motion);
        assert_eq!(links.contains("func gesturePressScale("), gestures);
        assert_eq!(
            links.contains("GestureSessionHost.sample("),
            gestures && motion
        );
        assert_eq!(links.contains(".pressScale(for:"), gestures && motion);
    }
}
