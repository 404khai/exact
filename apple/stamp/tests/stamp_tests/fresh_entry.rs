use super::*;

#[test]
fn nonroot_entry_needs_a_linked_host() {
    let app = TempDir::new().unwrap();
    let sdk = SdkTarget::Device;
    let manifest = HostPackManifest::default_for(sdk);
    for (routed, start) in [(true, "/"), (false, "/gallery"), (true, "/gallery")] {
        write_hello_app(
            app.path(),
            serde_json::json!({"app":{"id":"com.example.entry","name":"Entry"}, "start_url":start}),
        );
        if routed {
            fs::write(
                app.path().join("app.contract"),
                r#"routes nav:
  home "/"
  gallery "/gallery"
component App:
  view:
    text "Entry"
"#,
            )
            .unwrap();
        }
        let result = classify(&ClassifyRequest {
            app_dir: app.path(),
            overrides: Default::default(),
            sdk,
            host_target: Target::LinuxX64,
            host_env: HostEnvironment::default(),
            development_host: Some(DevelopmentHost {
                manifest: &manifest,
                part_pin: None,
            }),
        })
        .unwrap();
        assert_eq!(
            result.stampable,
            !routed || start == "/",
            "{:?}",
            result.native_reasons
        );
        assert_eq!(
            result
                .native_reasons
                .iter()
                .any(|r| r.key.as_deref() == Some("/start_url")),
            routed && start != "/"
        );
    }
}
