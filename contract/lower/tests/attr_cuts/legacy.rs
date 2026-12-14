use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "ebe4744c4d64740db9e2fc05324452104bee248c42e6816996a550431d794296",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "39772c34bc975da449e55dd7855bd91bd292a00496bae4ffb89760093f8778eb",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "0e2e1ec62be75950c705814008abb639c59f64e7365b2ce2927f0935f22a700f",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "f5846d6721eb9d16c2f7a53bc97e015a553fdec436f65cdd8ce7db7962835910",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "c5792e171828377a989587555672df72a789a30b02e10557cfd1931dc4a4239c",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "1ebea270deadb34a6bc30e0b19683f3d65d53324222adedc8aad272469af7d58",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "d248755d1dc839dc56f225c05814511540bb6a3ec7b70a1deef2fc2906e6d880",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "b51a39a677c6ef45fa6baa32cad5e62f4a5ab65f75328efecf6ef79bf641bb8c",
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
            "6739c9ab3f5185698ffea5d3c96428aed5c5038bbceaa5e746840dce092c033a",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "213db03a26af9a852c339ddb70f6d72fad4cd00e6f57e9e368a2bd2ef82ec3d5",
        ),
        (
            "feOrder",
            "dff9db2e211a0261cbf27091779cf9894aef536d1b645be6db2c4a79df83eeff",
        ),
        (
            "textX",
            "abd3933748c392bd31e4ac157cd208f7b69f1d7fa41ed376e6fc5ea1b430d445",
        ),
        (
            "textY",
            "c00640bc7220c241c718b43b0b40ebf53a5eda490d26788c5a27424cc5893c3f",
        ),
        (
            "textDx",
            "bf521dfd8ac26eddc410e6b7271ea967fda0d3df9c7040e201e1dff39d020b89",
        ),
        (
            "textDy",
            "9a3a9a4bb4abc6258c23a9395b74ee16fa278d30d35d3045b430e004d5fc364e",
        ),
    ];
    let lights = [
        (
            "lightX",
            "c6fa4ae17832aeac19b805eb652848f9083de4886a66d82c860d6ae8da930cff",
        ),
        (
            "lightY",
            "e113592595063e81ce4c08bce22fb07b2cc7957219a7dd58ca2af857b981bddf",
        ),
        (
            "lightZ",
            "45e6e6f71fbed72d6b74ae1df963ddb45fd4d197dd884742b6acaf64c6ba737c",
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
