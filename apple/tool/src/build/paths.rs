use super::*;

/// Preserve readable locations without embedding checkout or generated-directory names.
pub(super) fn source_paths(args: &mut Vec<String>, out: &Path, sdk: &str) {
    for (from, to) in [
        (root().display().to_string(), "exact3"),
        (out.display().to_string(), "exact3/generated/apple"),
        (sdk.to_string(), "sdk"),
    ] {
        for flag in ["-file-prefix-map", "-debug-prefix-map"] {
            args.extend([flag.into(), format!("{from}={to}")]);
        }
    }
    args.extend(strings(&[
        "-file-compilation-dir",
        "exact3",
        "-Xlinker",
        "-oso_prefix",
        "-Xlinker",
    ]));
    args.push(format!("{}/", root().display()));
}

/// Runtime availability alone cannot hide UIKit declarations from an older SDK.
pub fn fold_sdk_source(sdk: &str) -> Result<PathBuf> {
    let path = Path::new(sdk).join("SDKSettings.json");
    let bytes =
        fs::read(&path).map_err(|e| Failure::Environment(format!("{}: {e}", path.display())))?;
    let settings: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let source = settings["Version"]
        .as_str()
        .and_then(fold_source)
        .ok_or_else(|| {
            Failure::Environment(format!(
                "Missing or invalid SDK version in {}",
                path.display()
            ))
        })?;
    Ok(root().join("apple/swift").join(source))
}

fn fold_source(version: &str) -> Option<&'static str> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some(if (major, minor) >= (27, 1) {
        "FoldHinge.swift"
    } else {
        "FoldContinuous.swift"
    })
}

#[test]
fn fold_requires_ui_kit_declarations_from_the_27_1_sdk() {
    for version in ["26.5", "27.0.2"] {
        assert_eq!(fold_source(version), Some("FoldContinuous.swift"));
    }
    for version in ["27.1", "27.10.1", "28.0"] {
        assert_eq!(fold_source(version), Some("FoldHinge.swift"));
    }
    assert_eq!(fold_source(""), None);
    assert_eq!(fold_source("27.x"), None);
}

/// The list fixture's answers for its in-process check: each page and the search, from the
/// app's own data, answered at once.
pub(super) fn list_fixtures(app_dir: &Path) -> Result<String> {
    let row = |prefix: &str, file: &str| -> Result<serde_json::Value> {
        let body =
            fs::read_to_string(app_dir.join("data").join(file)).map_err(|e| e.to_string())?;
        Ok(serde_json::json!({"prefix": prefix, "method": "GET", "body": body}))
    };
    let mut rows = (1..=4)
        .map(|n| {
            row(
                &format!("https://list.example/rows/{n}"),
                &format!("page-{n}.json"),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    rows.push(row("https://list.example/search/", "search.json")?);
    Ok(serde_json::Value::Array(rows).to_string())
}

#[doc(hidden)]
pub fn build_scroll_only_automation_seed(app: &str, source: &Path) -> Result<Product> {
    app_product_at(
        Options {
            simulator: true,
            development: false,
            reference: false,
        },
        (app, source),
        true,
        false,
        None,
        BuildAction::LinkScrollOnlyAutomationSeed,
        None,
    )
}
