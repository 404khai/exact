use super::super::swift_hooks::SwiftHooks;
use super::entitle_simulator_native_views;
use std::path::Path;

#[test]
fn simulator_native_views_embed_keychain_entitlements_without_account_origin() {
    if !Path::new("/usr/bin/derq").exists() {
        eprintln!("skipped: /usr/bin/derq not present on this host");
        return;
    }
    let out = tempfile::tempdir().unwrap();
    let bundle = out.path().join("Hello.app");
    let mut args = Vec::new();
    entitle_simulator_native_views(&mut args, &bundle, "org.exact.native", true, true, false)
        .unwrap();
    assert!(args.iter().any(|a| a == "__entitlements"), "{args:?}");
    assert!(args.iter().any(|a| a == "__ents_der"), "{args:?}");
    assert!(out.path().join("Keychain.entitlements").is_file());
    assert!(out.path().join("Keychain.entitlements.der").is_file());
}

#[test]
fn native_view_entitlements_skip_non_native_device_and_account_origin_builds() {
    let out = tempfile::tempdir().unwrap();
    let bundle = out.path().join("Hello.app");
    for (simulator, native_views, has_account_origin) in [
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        let mut args = Vec::new();
        entitle_simulator_native_views(
            &mut args,
            &bundle,
            "org.exact.native",
            simulator,
            native_views,
            has_account_origin,
        )
        .unwrap();
        assert!(
            args.is_empty(),
            "expected no entitlement args for sim={simulator} nv={native_views} acct={has_account_origin}: {args:?}"
        );
    }
    assert!(!out.path().join("Keychain.entitlements").exists());
}

#[test]
fn ios_deployment_target_agrees_with_the_bundle_minimum() {
    use super::deployment_target;
    let dir = tempfile::tempdir().unwrap();
    let mut app = contract::Manifest::read(dir.path()).unwrap();
    let host = (super::prebuilt::TRIPLE.to_string(), "16.0".to_string());
    assert_eq!(deployment_target(true, None).unwrap(), host);
    assert_eq!(deployment_target(true, Some(&app)).unwrap(), host);
    app.json["host"] = serde_json::json!({"ios": {"minimumOS": "17.1.2"}});
    for (simulator, suffix) in [(true, "-simulator"), (false, "")] {
        let (triple, minimum) = deployment_target(simulator, Some(&app)).unwrap();
        assert_eq!(minimum, "17.1.2");
        assert_eq!(triple, format!("arm64-apple-ios17.1.2{suffix}"));
    }
    for invalid in ["15.9", "17.0-simulator", "", "17.0.0.1"] {
        app.json["host"]["ios"]["minimumOS"] = invalid.into();
        assert!(deployment_target(true, Some(&app)).is_err(), "{invalid}");
    }
}

#[test]
fn blur_links_only_the_text_renderers_the_product_can_use() {
    for (filter, tier2, label, glyph) in [
        ("none", false, false, false),
        ("blur(0px)", true, false, false),
        ("blur(2px)", false, true, false),
        ("blur(2px)", true, true, true),
    ] {
        let source = format!("component App:\n  view:\n    text \"Meal\" filter=\"{filter}\"\n");
        let plan = contract::compile(&source).unwrap();
        let mut sources = Vec::new();
        let hooks = super::swift_hooks::SwiftHooks {
            tier2_text: tier2,
            ..Default::default()
        };
        hooks.select_foreground_blur(&plan, false, &mut String::new(), &mut sources);
        let selected = |name: &str| sources.iter().any(|path| path.ends_with(name));
        assert_eq!(
            selected("ForegroundBlur.swift"),
            label,
            "{filter}, tier2={tier2}"
        );
        assert_eq!(
            selected("BlurredGlyphTextView.swift"),
            glyph,
            "{filter}, tier2={tier2}"
        );
    }
}

#[test]
fn video_retirement_forwards_the_departure_only_when_video_is_linked() {
    let applier = include_str!("../../../swift/ApplierApply.swift");
    assert!(applier.contains("retireVideo(self, view, keepingDisplay: departing)"));
    for video in [false, true] {
        let mut out = String::new();
        SwiftHooks {
            video,
            ..SwiftHooks::default()
        }
        .emit(&mut out);
        let hook = out.lines().find(|line| line.contains("func retireVideo("));
        assert_eq!(hook.is_some(), video);
        if let Some(hook) = hook {
            assert!(hook.contains("view.retireVideoView(child, keepingDisplay: keepingDisplay)"));
        }
    }
}

#[test]
fn only_a_product_with_a_switch_reaches_scene_switch() {
    use super::super::swift_hooks::SwiftHooks;
    let links = |hooks: SwiftHooks| {
        let mut out = String::new();
        hooks.emit(&mut out);
        out
    };
    assert!(!links(SwiftHooks::default()).contains("SceneSwitch"));
    let switch = links(SwiftHooks {
        switch_control: true,
        ..SwiftHooks::default()
    });
    assert!(switch.contains("func makeSwitchViewHook") && switch.contains("syncSwitchFace(id)"));
    assert!(!switch.contains(".colourscope"));
    let accented = links(SwiftHooks {
        switch_control: true,
        colour_scopes: true,
        ..SwiftHooks::default()
    });
    assert!(accented.contains("snapshot.row(UInt32(at), .colourscope)"));
}

#[test]
fn a_switch_without_handlers_posts_through_the_shown_native_entry() {
    use super::super::captured_inputs::CapturedInputs;
    let plan = contract::compile(
        "component App:\n  view:\n    input type=\"checkbox\" switch checked=true disabled=true aria-label=\"Locked\"\n",
    )
    .unwrap();
    let scrolled = CapturedInputs::for_plan(&plan, false, true, false, false).unwrap();
    assert!(
        scrolled.shown,
        "Switch.swift posts native input with the shown authority"
    );
}
