//! The carrier built from Caltrain's data crate, as a session builds it: cold, then from its
//! cache, and answering `defaultLocation` over the pipe. Hourly: the cold build compiles the
//! runner.
use exact_data_seam::Value;
use exact_engine_api::Reply;
use exact_engine_carrier::{built, Answered, Asked, Carrier, Heard};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

fn caltrain_app(app: &Path) {
    let tree = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let data = app.join("data");
    fs::create_dir_all(data.join("src")).unwrap();
    let fixture = tree.join("apps/caltrain/data/src");
    for entry in fs::read_dir(fixture).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), data.join("src").join(entry.file_name())).unwrap();
    }
    let seam = toml::Value::try_from(tree.join("data/seam")).unwrap();
    fs::write(
        data.join("Cargo.toml"),
        format!(
            r#"[package]
name = "caltrain-data"
version = "0.1.0"
edition = "2021"
[dependencies]
exact-data-seam = {{ path = {seam} }}
"#
        ),
    )
    .unwrap();
}

#[test]
#[ignore = "hourly: a cold build of the runner"]
fn caltrains_carrier_builds_once_and_answers() {
    let scratch = tempfile::tempdir().unwrap();
    let app = scratch.path().join("Caltrain app");
    caltrain_app(&app);
    let cold = Instant::now();
    let exe = built(&app).unwrap();
    let cold = cold.elapsed();
    let warm = Instant::now();
    assert_eq!(built(&app).unwrap(), exe);
    let warm = warm.elapsed();
    eprintln!("carrier build: cold {cold:?}, warm {warm:?}");
    let (tell, heard) = std::sync::mpsc::channel();
    let mut carrier = Carrier::start(Command::new(&exe), move |h| drop(tell.send(h))).unwrap();
    let args = Value::list(vec![]).to_bytes();
    let asked = Asked {
        key: 7,
        source: "defaultLocation".into(),
        args,
    };
    carrier.ask(&asked).unwrap();
    let at = Value::record(vec![Value::Number(37.3947), Value::Number(-122.0763)]);
    let answered = Answered {
        key: 7,
        reply: Reply::Called(Ok(at.to_bytes())),
    };
    let heard = heard.recv_timeout(Duration::from_secs(30)).unwrap();
    assert_eq!(heard, Heard::Answered(answered));
    drop(carrier);
}

#[test]
fn an_app_without_a_data_crate_is_refused_with_the_fix() {
    let dir = tempfile::tempdir().unwrap();
    let refused = built(dir.path()).unwrap_err();
    assert!(
        refused.contains(
            &dir.path()
                .join("data")
                .join("Cargo.toml")
                .display()
                .to_string()
        ) && refused.contains("impl DataSource for"),
        "{refused}"
    );
}
