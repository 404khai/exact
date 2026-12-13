use super::*;
use crate::cache::{check_manifest, fast};
use crate::{Component, Manifest, Target};
use std::fs;

#[test]
fn seeded_windows_cache_admission() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("bin")).unwrap();
    let exe = root.join("bin/exact.exe");
    fs::write(&exe, b"abcd").unwrap();
    let mut manifest = Manifest {
        version: 2,
        commit: "a".repeat(40),
        target: Target::WindowsX64.tag().into(),
        component: Component::Core,
        parts: BTreeMap::new(),
        files: BTreeMap::from([(
            "bin/exact.exe".into(),
            crate::File {
                bytes: 4,
                executable: true,
                sha256: crate::digest(b"abcd"),
            },
        )]),
    };
    let bytes = serde_json::to_vec(&manifest).unwrap();
    fs::write(root.join("manifest.json"), &bytes).unwrap();
    let files = check_manifest(root, &manifest).unwrap();
    let mut marker = Complete::verified("pin", 42, crate::digest(&bytes), files);
    let at = root.join(".complete.json");
    let save = |m: &Complete| fs::write(&at, serde_json::to_vec(m).unwrap()).unwrap();
    save(&marker);
    assert!(fast(root, "pin").unwrap());
    let stamp = marker.files.get_mut("bin/exact.exe").unwrap();
    let original = stamp.changed;
    stamp.changed.1 ^= 100;
    save(&marker);
    assert!(!fast(root, "pin").unwrap());
    marker.files.get_mut("bin/exact.exe").unwrap().changed = original;
    save(&marker);
    fs::rename(&exe, root.join("prior")).unwrap();
    fs::write(&exe, b"abcd").unwrap();
    assert_eq!(
        fast(root, "pin").unwrap_err().code,
        "toolchain.manifest-mismatch"
    );
    fs::remove_file(root.join("prior")).unwrap();
    assert!(!fast(root, "pin").unwrap());
    let replaced = check_manifest(root, &manifest).unwrap();
    assert_ne!(
        marker.files["bin/exact.exe"].inode,
        replaced["bin/exact.exe"].inode
    );
    manifest.files.get_mut("bin/exact.exe").unwrap().executable = false;
    assert!(check_manifest(root, &manifest)
        .unwrap_err()
        .reason
        .contains("mode"));
    manifest.component = Component::Browser;
    manifest.target = "any".into();
    fs::create_dir_all(root.join("session/web")).unwrap();
    fs::write(root.join("session/web/helper.mjs"), b"export {}").unwrap();
    manifest.files.insert(
        "session/web/helper.mjs".into(),
        crate::File {
            bytes: 9,
            executable: true,
            sha256: crate::digest(b"export {}"),
        },
    );
    fs::write(
        root.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    check_manifest(root, &manifest).unwrap();
    fs::write(&at, b"{").unwrap();
    assert!(!fast(root, "pin").unwrap());
    fs::remove_file(&at).unwrap();
    fs::create_dir(&at).unwrap();
    assert_eq!(
        fast(root, "pin").unwrap_err().code,
        "toolchain.incomplete-cache"
    );
}
