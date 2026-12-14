use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "46881a409a299ff26cc11018f7ef9f7655d58af90f9d7307727a3690c01f6016",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "777ecbec8b095bd9ca5f2ff7d83f5a0f7594bb5c6ad6fad6fe494687a4459340",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "5b806f5661a1ef5daf625516207d708c4e31a9a6b0aeb50e3eb35cfa3f973e5f",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "edbe7577cf365fefb2d88267c7f47e22ecd5d155ce1841e5173c324f9659d436",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "357275fe1d7730277c6c507dcc676fe954d709f7d30aa58d29e5c4ee4007b612",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "0f580f626f15e56a806e9daf266b768000658183df9b708f4ff045c5f74113ba",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "88621a001980566b940bd767ded2f7f103e028bfb5e190b2253427321260cecd",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "cc08c7253dcf1c1d01f9c3b72211515024bbaf77ab9b586a5218be708e04a051",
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
            "0223fec7335abc2f17296a0ad6bb84c45f1356bb43ac8f33d6e9c774b8e58e47",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "57c9dd443f05722915d6cbf5ed7bf03c9a721bde09b676b6309e61caf8a77e4b",
        ),
        (
            "feOrder",
            "842f33d407eeb5c01d17efdec6d5fb83adc2e7637ac3fb22ff5bc93abc9edc44",
        ),
        (
            "textX",
            "688015fa33c9678b5cdffe46b34defa57b188e26f70e1aa6a5d522622a0b61ba",
        ),
        (
            "textY",
            "418b131de56fc3805eea38f4b7e8ff3c62c63a61d17ba2a63df9e956fdf759f8",
        ),
        (
            "textDx",
            "6af52a38dd332b8a43568cef829623793b61a56ab5cda51624293c4398a2a601",
        ),
        (
            "textDy",
            "b229df0de065cb76adbf92e0d5ed82ba5a5d7b1f4f6ba46d2ffaa79263173eff",
        ),
    ];
    let lights = [
        (
            "lightX",
            "947540ee9de4f23c0d484f8646a86bac36e227850c6b9f47027db5648514472a",
        ),
        (
            "lightY",
            "4f536107d2fdd4c45270070b1cd181d692e05c90dc79fbf076d8face43d6f66c",
        ),
        (
            "lightZ",
            "223416c9bfa4cd91af7aa00ceaa2042830a0069c371f031d4bbcbe1755550940",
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
