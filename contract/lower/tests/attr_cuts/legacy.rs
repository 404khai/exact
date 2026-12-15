use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "59367b0958f22becb9e1957a3c00f1bdb96882bf8519229bdbe9f41f8fed2325",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "047937e38e06925669a7490df598c05bab436d2f2f5885fe5debb999791e3a11",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "03917301df3ba47e0b009c1614cec1da3e88a1ad573c5dd689ae85c6a19e80ff",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "9d686fe247cb4f765d16c18695b598e14eb37a5984f465c7e04f283085bed9b9",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "f9a46adadcbcb26eab6d99320cbb5dae6a362f48a48c6c5a06e1810038d98b2c",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "3453259a470a8d498f42724a2a7ff3eaec58e434ab4db22bb1956310352c2a87",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "e79967e33c4e92cb1abe3b53149511ad208184ea441a1f66f881d6bce131e36c",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "c1d28fb89fd7317fbb08071c17b936b21f2c11d37aca5675e21c77255e577d27",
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
            "e41d8b250a536319a0e29f01a641aed3424f12e0107c80828ed709db69bf1adc",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "8df76a408e7671b7a49d4a3322c68b21e5142d2a1a1e8aceb5d1c0feb4e70a4f",
        ),
        (
            "feOrder",
            "33447e691c5054246f56eff0a0d39d97c2569a1dd4c20749ee0736c2c6a3baae",
        ),
        (
            "textX",
            "269a7c6ed993b0c540c64334eee1160705558dba06947a96ac8bb953d362875d",
        ),
        (
            "textY",
            "1f6fa41a2744f2d0bcefc285f9ecfd60595ce11b777e98bd4b6b8cad4cfdb1e8",
        ),
        (
            "textDx",
            "fb79b0103ebf245af92ca1ff4221a0226ded700b31341109ebe2259c7add7ea3",
        ),
        (
            "textDy",
            "b481767086425bda1f0331fed5c6711049c8615f50b50e5c0b343d40a4fb4d2a",
        ),
    ];
    let lights = [
        (
            "lightX",
            "3d184be5e43ee2d6d61d8143f836c9dd1cfdfa9858e264cfd8728e03375bd5b3",
        ),
        (
            "lightY",
            "981bab90b891e16ac8c4a42bda19c69c9b4fe9de6ce53bc5cb6394f8b2d39450",
        ),
        (
            "lightZ",
            "a236d93488b21e72fc7615edc183c0fc924a5de800447a4af1e41cadfa2ce15f",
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
