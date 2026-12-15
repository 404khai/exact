use std::path::{Path, PathBuf};

#[test]
fn bar_publication() {
    let temporary = tempfile::tempdir().unwrap();
    let out = std::env::var_os("EXACT_BAR_SITE")
        .map(PathBuf::from)
        .unwrap_or_else(|| temporary.path().join("site"));
    let result = publish(&out, std::env::var_os("EXACT_BAR_DEVELOPMENT").is_some());
    std::fs::write(
        out.join("reading.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .unwrap();
}

fn publish(out: &Path, development: bool) -> serde_json::Value {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/web-fixture");
    let built = exact_static_web::build(&exact_static_web::Build {
        app,
        out: out.to_path_buf(),
        development,
        fragment: None,
    });
    assert_eq!(built.exit_code, 0, "{:?}", built.findings);
    assert!(out.join("routes.json").is_file());
    serde_json::to_value(built.result).unwrap()
}

#[test]
fn continuation_shares_equality_and_omits_unneeded_requests() {
    let temporary = tempfile::tempdir().unwrap();
    let site = temporary.path().join("site");
    let result = publish(&site, false);
    let path = result["regions"]["continuation"].as_str().unwrap();
    let script = std::fs::read_to_string(site.join(path.trim_start_matches('/'))).unwrap();
    let docs = result["regions"]["templates"]["docs"].as_str().unwrap();
    let template = std::fs::read_to_string(site.join(docs.trim_start_matches('/'))).unwrap();
    let (bound, _) = exact_static_web::chunk_api::session_names(&script).unwrap();
    assert!(bound.contains("equal"));
    assert!(template.contains("equal("));
    assert!(!template.contains("const equal="));
    assert!(
        exact_static_web::chunk_api::missing_session_helpers(&template, &["equal"])
            .unwrap()
            .is_empty()
    );
    for helper in ["routeGates", "deliver", "release", "schedule"] {
        let definition = format!("function {helper}(");
        let shipped = |source: &str| source.contains(&definition);
        assert!(!shipped(&script), "continuation delivers {helper}");
        let seed = format!("{script}\n{definition}){{}}");
        assert!(shipped(&seed), "{helper} seed escaped the script check");
    }

    assert!(
        !script.contains("regionInitial[2]"),
        "the fixture's navigate handler forwards the carried address through a local"
    );
}
