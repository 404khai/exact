use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "ee81292ae5db9e3a871e78c8d8e35b30dd035ae40a4b5a1e65ecce74cdf77e4f",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "6a485efff9cfbef6a73740428af1439a50773d1b68a933408233e0938e90a730",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "e618c09edd8ae3d3472b4f59798cca38917dd910b3f6fa2ad9b24fc84ec5b033",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "6c8851b8b82af84140e14ae4561546b8c912f6d8e02114222938932291cee9ab",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "4bc0db02a21bfc36510a8c06df23c21b063c5f583ff17e799d632493edfcb5f7",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "bc5aa0d71a815bb0d691806189cb22dc6db7338bcdb7c90c2cc89847a99fd32d",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "e31e30f77b35a5a585371c9583a484a63f0ad72cc051e2e6d16260a5e8130063",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "fc22f2b739b918b66dad8b1754a0b57f0db9bff408558c22c4414ab51ff8f84c",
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
            "fe3cb44e883787f197413fcf3c703905e35721f7fca665f25d60f9f1c3866673",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "030569c31d2fa2255356a59ad317d29b605bb7b394ae98c10e36c6c2794d1c11",
        ),
        (
            "feOrder",
            "21c222527876b76e5916d147ad03a109ac755f233a1e6cb52c4ab87f78ccb5e1",
        ),
        (
            "textX",
            "6faf30d773f331dd6276debc71e1eeb66edf32bd18f2e274c5c0e3be20ff4626",
        ),
        (
            "textY",
            "0961eb31f006bc9ceea6de692332a793107ccd31c4e1256a99630014cd94b0b5",
        ),
        (
            "textDx",
            "e6e7fafeaf5067bac333fcc86bbaf63365950e32203f162cce36da7ae53628e6",
        ),
        (
            "textDy",
            "09735d475271b9d97ba0c1b3d7005a9828afa14cfb187e00bbac4a0ab00e6934",
        ),
    ];
    let lights = [
        (
            "lightX",
            "37cbf22c8a1ee8267e274bdc543113539c38819b644cb5351142f6bd624137b9",
        ),
        (
            "lightY",
            "d9290b84f4e61f1769ea108e43d1979dabd1471b48f29f4bf31d691f90fdc71a",
        ),
        (
            "lightZ",
            "f2fffd76fca604530e90a5dea22f821e5ef224c12b95d19ed1f47e9ca33835f5",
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
