use super::*;

#[test]
fn migration_locates_child_tasks_in_the_authored_app() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let app = r#"use Clock as Face from "./clock.contract"
component Dashboard
  task refresh mount
    every(1000, update)
  action update
    let done = true
  view
    column
      Face()
      Face()
      Badge()
component Badge
  task expire mount
    after(500, dismiss)
  action dismiss
    let done = true
  view
    text "task refresh mount"
"#;
    // The shape gains a closing brace before the first component in this import.
    let clock = r#"shape Time
  hour: number
component Clock
  state running = true
  task pulse when running and true
    every(1000, tick)
  task stop mount
    after(5000, tick)
  action tick
    running = false
  view
    text "Clock"
"#;
    std::fs::write(root.join("app.contract"), app).unwrap();
    std::fs::write(root.join("clock.contract"), clock).unwrap();
    std::fs::write(root.join("unrelated.contract"), app).unwrap();
    let mut steps = Vec::new();
    migration_checklist(root, &mut steps).unwrap();
    let warnings: Vec<_> = steps
        .iter()
        .filter(|s| s.contains("type-child-resource"))
        .collect();
    assert_eq!(warnings.len(), 3, "{steps:?}");
    for (site, child, task) in [
        ("app.contract:13:3", "Badge", "expire"),
        ("clock.contract:5:3", "Clock", "pulse"),
        ("clock.contract:7:3", "Clock", "stop"),
    ] {
        assert!(
            warnings.iter().any(|s| s.starts_with(site)
                && s.contains(child)
                && s.contains("Dashboard")
                && s.contains(&format!("task {task} when visible"))
                && s.contains("per instance")),
            "{steps:?}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(root.join("clock.contract")).unwrap(),
        clock
    );
}

#[test]
fn web_bundle_skips_size_measurement() {
    let temp = tempfile::tempdir().unwrap();
    for development in [false, true] {
        let options = exact_static_web::Build {
            app: Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello"),
            out: temp.path().join(development.to_string()),
            development,
            fragment: None,
        };
        let site = publish_web(&options, "test");
        let files = site.result["files"].as_array().unwrap();
        assert!(!files.is_empty());
        assert!(files.iter().all(|f| f.get("brotli").is_none()));
    }
}

#[test]
fn macos_sdk_accepts_a_versioned_xcode_bundle_or_its_developer_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let bundle = tmp.path().join("Xcode-Beta.app");
    let developer = bundle.join("Contents/Developer");
    let sdks = developer.join("Platforms/MacOSX.platform/Developer/SDKs");
    std::fs::create_dir_all(&sdks).unwrap();
    assert!(!has_macos_sdk(&bundle));
    std::fs::create_dir(sdks.join("MacOSX.sdk")).unwrap();
    assert!(has_macos_sdk(&bundle) && has_macos_sdk(&developer));
}

use super::host::{
    decide, resolve_ios_sdk, resolve_signer, resolve_swift, signer_command, Signer, SDK_VARIABLE,
    SIGNER_VARIABLE, SWIFT_VARIABLE,
};
use exact_apple_stamp::SdkTarget;

fn sdk_directory(tmp: &Path, name: &str) -> PathBuf {
    let sdk = tmp.join(name);
    std::fs::create_dir_all(&sdk).unwrap();
    std::fs::write(sdk.join("SDKSettings.json"), b"{}").unwrap();
    sdk
}

#[test]
fn a_configured_sdk_must_hold_sdk_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let empty = tmp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let sdk = sdk_directory(tmp.path(), "iPhoneOS.sdk");

    let reason = resolve_ios_sdk(None).unwrap_err();
    assert!(reason.contains(SDK_VARIABLE), "{reason}");
    let reason = resolve_ios_sdk(Some(empty.into_os_string())).unwrap_err();
    assert!(
        reason.contains(SDK_VARIABLE) && reason.contains("SDKSettings.json"),
        "{reason}"
    );
    assert_eq!(
        resolve_ios_sdk(Some(sdk.clone().into_os_string())).unwrap(),
        sdk
    );

    // A bundle that holds the SDK a level down is accepted.
    let bundle = tmp.path().join("darwin.artifactbundle");
    std::fs::create_dir(&bundle).unwrap();
    std::fs::rename(&sdk, bundle.join("iPhoneOS.sdk")).unwrap();
    assert_eq!(
        resolve_ios_sdk(Some(bundle.clone().into_os_string())).unwrap(),
        bundle
    );
}

#[test]
fn a_swift_compiler_is_explicit_then_found_on_the_path() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let empty = tmp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();

    let reason = resolve_swift(None, Some(empty.as_os_str())).unwrap_err();
    assert!(reason.contains(SWIFT_VARIABLE), "{reason}");

    let swiftc = bin.join("swiftc");
    std::fs::write(&swiftc, b"").unwrap();
    assert_eq!(resolve_swift(None, Some(bin.as_os_str())).unwrap(), swiftc);
    let named = empty.join("swiftc-6.1");
    std::fs::write(&named, b"").unwrap();
    assert_eq!(
        resolve_swift(Some(named.clone().into_os_string()), Some(bin.as_os_str())).unwrap(),
        named
    );
}

#[test]
fn a_signer_is_explicit_then_native_codesign_then_rcodesign_on_the_path() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let empty = tmp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();

    let rcodesign = bin.join("rcodesign");
    std::fs::write(&rcodesign, b"").unwrap();
    assert_eq!(
        resolve_signer(
            Some(rcodesign.clone().into_os_string()),
            Some(empty.as_os_str())
        )
        .unwrap(),
        Signer::Rcodesign(rcodesign.clone())
    );
    let missing = tmp.path().join("missing");
    let reason = resolve_signer(Some(missing.into_os_string()), None).unwrap_err();
    assert!(
        reason.contains(SIGNER_VARIABLE) && reason.contains("not a file"),
        "{reason}"
    );

    if !Path::new("/usr/bin/codesign").is_file() {
        assert_eq!(
            resolve_signer(None, Some(bin.as_os_str())).unwrap(),
            Signer::Rcodesign(rcodesign)
        );
        let reason = resolve_signer(None, Some(empty.as_os_str())).unwrap_err();
        assert!(
            reason.contains(SIGNER_VARIABLE) && reason.contains("rcodesign"),
            "{reason}"
        );
        // An explicit codesign keeps Apple's flags.
        let codesign = bin.join("codesign");
        std::fs::write(&codesign, b"").unwrap();
        assert_eq!(
            resolve_signer(Some(codesign.clone().into_os_string()), None).unwrap(),
            Signer::Codesign(codesign)
        );
    }
}

#[test]
fn rcodesign_signs_where_codesign_takes_flags() {
    let bundle = Path::new("/build/App.app");
    let entitlements = Path::new("/build/entitlements.plist");
    let arguments = |signer: Signer, sdk: SdkTarget| {
        let command = signer_command(&signer, sdk, bundle, entitlements);
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let rcodesign = Signer::Rcodesign(PathBuf::from("/usr/local/bin/rcodesign"));
    assert_eq!(
        arguments(rcodesign.clone(), SdkTarget::Device),
        [
            "sign",
            "--entitlements-xml-file",
            "/build/entitlements.plist",
            "/build/App.app"
        ]
    );
    // The simulator reads its entitlements from the linker sections.
    assert_eq!(
        arguments(rcodesign, SdkTarget::Simulator),
        ["sign", "/build/App.app"]
    );
    let codesign = Signer::Codesign(PathBuf::from("/usr/bin/codesign"));
    assert_eq!(
        arguments(codesign, SdkTarget::Device),
        [
            "--force",
            "--sign",
            "-",
            "--entitlements",
            "/build/entitlements.plist",
            "/build/App.app"
        ]
    );
}

#[test]
fn a_host_without_xcode_is_told_exactly_what_a_signed_ios_build_needs() {
    let sdk = PathBuf::from("/sdk");
    let swift = PathBuf::from("/swiftc");
    let no_sdk = || Err(format!("{SDK_VARIABLE} is unset"));
    let no_swift = || Err(format!("{SWIFT_VARIABLE} is unset"));
    let no_signer = || Err(format!("{SIGNER_VARIABLE} is unset"));

    // A local Swift module link needs the SDK and a swiftc, and names the one it lacks.
    let refused = decide(
        false,
        true,
        false,
        true,
        no_sdk(),
        Ok(swift.clone()),
        no_signer(),
    )
    .unwrap_err();
    assert_eq!(refused.id, "build.host-unavailable");
    assert!(
        refused.message.contains(SDK_VARIABLE),
        "{}",
        refused.message
    );
    let refused = decide(
        false,
        true,
        false,
        true,
        Ok(sdk.clone()),
        no_swift(),
        no_signer(),
    )
    .unwrap_err();
    assert_eq!(refused.id, "build.host-unavailable");
    assert!(
        refused.message.contains(SWIFT_VARIABLE),
        "{}",
        refused.message
    );

    // A configured host links local modules, and an unsigned build asks for no signer.
    let host = decide(
        false,
        true,
        false,
        true,
        Ok(sdk.clone()),
        Ok(swift.clone()),
        no_signer(),
    )
    .expect("a configured host links local modules");
    assert_eq!(
        (host.sdk.as_ref(), host.swift.as_ref()),
        (Some(&sdk), Some(&swift))
    );
    assert_eq!(host.signer, None);

    // Stamping a prebuilt host needs no SDK at all.
    assert_eq!(
        decide(false, false, false, true, no_sdk(), no_swift(), no_signer()).unwrap(),
        Default::default()
    );

    // A signed build needs a signer even when it stamps a prebuilt host.
    let refused = decide(
        false,
        false,
        false,
        false,
        no_sdk(),
        no_swift(),
        no_signer(),
    )
    .unwrap_err();
    assert_eq!(refused.id, "build.signing-unavailable");
    assert!(
        refused.message.contains(SIGNER_VARIABLE),
        "{}",
        refused.message
    );

    // An `.ipa` still needs ditto, which only macOS has.
    let refused = decide(false, true, true, false, Ok(sdk), Ok(swift), no_signer()).unwrap_err();
    assert!(refused.message.contains("ditto"), "{}", refused.message);

    // A macOS host keeps Xcode's tools and signs with codesign.
    let native = decide(true, true, true, false, no_sdk(), no_swift(), no_signer())
        .expect("a macOS host builds with Xcode");
    assert_eq!(native.sdk, None);
    assert_eq!(
        native.signer,
        Some(Signer::Codesign(PathBuf::from("/usr/bin/codesign")))
    );
}
