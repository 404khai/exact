//! Formatting module keywords preserves their dotted names.

const HEAD: &str = "use getCurrentPosition, geolocationStatus, GeolocationPosition, GeolocationStatus from \"@exact/geolocation\"\n";

fn locate(call: &str) -> String {
    format!(
        "component App\n  mutation located as shape GeolocationPosition\n  action locate\n    send located = {call}\n  view\n    button press=locate\n      text \"go\"\n"
    )
}

#[test]
fn fmt_keeps_a_dotted_keyword_tight() {
    let src = format!(
        "{HEAD}{}",
        locate("getCurrentPosition(maximumAge=600000, apple.desiredAccuracy=\"threeKilometers\")")
    );
    let out = contract_syntax::fmt::format(&src).unwrap();
    assert!(
        out.contains("apple.desiredAccuracy=\"threeKilometers\""),
        "{out}"
    );
}

#[test]
fn module_call_repairs_use_the_local_alias() {
    let app = crate::diagnostics::App::new("bell-alias");
    app.write(
        "app.json",
        r#"{"app":{"id":"com.example.reader","name":"Reader"},"packages":{"@fixture/bell":{}}}"#,
    );
    app.write(
        "node_modules/@fixture/bell/package.json",
        include_str!("../bell/package.json"),
    );
    app.write(
        "node_modules/@fixture/bell/exact.json",
        include_str!("../bell/exact.json"),
    );
    for (path, contents) in [
        ("apple/exact.json", include_str!("../bell/apple/exact.json")),
        ("web/exact.json", include_str!("../bell/web/exact.json")),
        ("apple/Bell.swift", include_str!("../bell/apple/Bell.swift")),
        ("web/index.js", include_str!("../bell/web/index.js")),
    ] {
        app.write(&format!("node_modules/@fixture/bell/{path}"), contents);
    }
    for (body, id, repair) in [
        (
            "resource last = chime(tag=\"hello\") as shape BellStatus",
            "contract-module-kind",
            "send m = chime(…)",
        ),
        (
            "mutation last as shape BellStatus\n  action go\n    send last = chime(tag=\"hello\")",
            "contract-module-answers",
            "`chime(…)`",
        ),
        (
            "mutation last as shape BellStatus\n  action go\n    send last = checkBell()",
            "contract-module-kind",
            "resource r = checkBell(…)",
        ),
        (
            "action go\n    checkBell()",
            "contract-module-kind",
            "resource r = checkBell(…)",
        ),
    ] {
        let src=format!("use bellStatus as checkBell, ring as chime, BellStatus from \"@fixture/bell\"\ncomponent App\n  {body}\n  view\n    text \"hello\"\n");
        let path = app.write("app.contract", &src);
        let error = contract::compile_path(&path).unwrap_err();
        assert_eq!(error.id, id, "{error:?}");
        assert!(error.message.contains(repair), "{error:?}");
    }
}
