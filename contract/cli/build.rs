//! Split the shared app manifest schema once when building the compiler.

use serde_json::Value;
use std::{env, fs, path::PathBuf};

fn main() {
    let path = "../../tools/browser/app.schema.json";
    println!("cargo:rerun-if-changed={path}");
    let mut root: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut rows = vec![String::new()];
    for section in ["properties", "$defs"] {
        for rule in root[section].as_object_mut().unwrap().values_mut() {
            rows.push(rule.to_string());
            *rule = (rows.len() - 1).into();
        }
    }
    rows[0] = root.to_string();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("app_schema.rs"), format!("&{rows:?}")).unwrap();
}
