use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "31ecc1baf7dd7a525f67b3bc105207f00ca5e91abe1e96d4bc8e08382215a1a8",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "494e2a70120bb860e6ea1904de1d4c929a74efe81d2b65bd1da29c3ffeb3093d",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "29a1c33302e5d2258aa7cfc91a3288007418b9e8d8ee3286c0880851bef21279",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "5d54a164f3b5972159a7c2b4225ba6d02c078776a686a1831b8fe71d22a0bbb9",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "38007ffee0f4edf49170d427be3f64be631e12840e4750a56ff81c9795d91a65",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "d9ad041a297dd3fdcab178b49bf0be5d58d60d380b3ec3510e0d99db55f92e74",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "2d4fd14c3445b478b0e3dac6484f26f29f5afca64a1a36db42cc3129558004f5",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "d075bb6fade4d05a795871fdb57e80c5204b62dbdcd0a8a8a0e2509ce232b171",
        ),
    ];
    for mapped in [false, true] {
        let outcomes: Vec<_> = legacy
            .iter()
            .filter_map(|(view, expected)| match lower(view, mapped) {
                Ok(plan) if sha(&plan) == *expected => None,
                Ok(plan) => Some(format!("{view}: {} != {expected}", sha(&plan))),
                Err(errors) => Some(format!("{view}: {errors:?}")),
            })
            .collect();
        assert!(outcomes.is_empty(), "{}", outcomes.join("\n"));
        refused(
            "button \"OK\" -exact-press-opacity-to=0.5",
            "`:active`",
            mapped,
        );
    }
}

#[test]
fn grouped_list_requires_list_style_directly() {
    for style in ["inset-grouped", "grouped", "plain"] {
        let view = format!("list listStyle=\"{style}\"");
        for mapped in [false, true] {
            let plan = lower(&view, mapped).unwrap();
            let row = plan
                .nodes
                .iter()
                .flat_map(|node| node.bindings.iter())
                .map(|id| plan.binding(id))
                .find(|row| row.kind == BindingKind::Prop && row.id == PropId::ListStyle as u16)
                .unwrap();
            assert!(row.written, "{view}");
        }
    }
}

#[test]
fn proposed_replacements_select_different_bindings() {
    for (old, new) in [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "image \"/icon.png\" accent-color=\"red\"",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "image \"symbol:add\" color=\"red\"",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "button \"OK\" accent-color=\"red\"",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "svg width=32 height=32 color=\"red\"",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "button \"OK\" appearance=\"none\"\n      :active\n        opacity=0.5",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "video \"/clip.mp4\" wakelock=\"screen\"",
        ),
    ] {
        for mapped in [false, true] {
            assert_ne!(digest(old, mapped), digest(new, mapped), "{old}\n{new}");
        }
    }
}

#[test]
fn tint_keeps_motion_and_the_shared_and_disabled_values() {
    let source = r#"keyframes Tint
  from -exact-tint-color="red"
  to -exact-tint-color="blue"

style Ink
  -exact-tint-color="red"

component App
  state muted = true
  view
    image "/icon.png" class=Ink disabled=muted transition="-exact-tint-color 1s" animation="Tint 1s"
      :disabled
        -exact-tint-color="gray"
"#;
    for mapped in [false, true] {
        assert_eq!(
            sha(&compile(source, mapped).unwrap()),
            "a60f2e8817305db1ae84ddcedd453bdb5abdb744880cda6160701febc1435ea5",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "0c485036a56e8d3183e2c70a94bf91407cda2ee53b1c7a2e589ca97a9a6f7119",
        ),
        (
            "feOrder",
            "467bd3f38e93ab7828df28e7d78d4bfac36205e3d0a80767ac9a3dd0fbb14d0b",
        ),
        (
            "textX",
            "814c491724e4e7098a79afa41133baed7481570e373766f7a32d1af284d4a471",
        ),
        (
            "textY",
            "cbb5c5ce4e3440351849c7a75d47b71ab3e901d117c37815b8f8c325ee4877f0",
        ),
        (
            "textDx",
            "cb4c33c7a0155ea646a7cea1bcc84c17bbe5f45e497603b3d16abf8148151b06",
        ),
        (
            "textDy",
            "f4ae474e0c1c1134f261ecc30968829a5139ba19870f96699eeac3f3e962c7a6",
        ),
    ];
    let lights = [
        (
            "lightX",
            "60760769b4285831814a81d2572c3dc427954b7475c5d585c751e845ac436636",
        ),
        (
            "lightY",
            "e801d1ff0082205c00aaf9ef87f0ad7646a5cb728642fb7c398bd53548b58981",
        ),
        (
            "lightZ",
            "15c74bdc2244d8351b954a9d195a19ace1b5ee3c452d90ea6d8c1aa7a50869ac",
        ),
    ];
    for mapped in [false, true] {
        for (old, prior) in text {
            assert_eq!(
                digest(&format!("text \"Words\" {old}=\"2\""), mapped),
                prior,
                "{old}"
            );
        }
        for (old, prior) in lights {
            assert_eq!(digest(&svg("feOffset", old, "2"), mapped), prior, "{old}");
        }
    }
}
