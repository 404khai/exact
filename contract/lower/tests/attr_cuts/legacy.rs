use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "df2effa61baffe7fc7d6af0b4a3e5d19a1d13418b7555a8733730a6b400d681f",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "ab9a9b3c3b50d21213b633fd4b260890c73f6a13a8f7524f44d80270da75ff55",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "197aef28eea36248f54797b679f92c2c39aed6d9fd2f5ada45ef849f64c651d2",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "7c63e0dea0596bcf02c4e5c576116bb9ac41b0ad8a39fd4175c509271d502717",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "675ca10d2677a73ce5185e1966a220f5a0f604a06879f58466f8998f954350b8",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "eb61c5e25f3750b3d7d448e82c76aa6ecaffc87364f6f0d6b1da46b9662521d0",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "8d33a9674903faff9df92226fcd01f1e4ff9760ac4fd0ab41810eecb66ccbbe3",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "a75e31db899d0da8e50931fb5435c0fb30defa1d7deddbb419921ad627b353f3",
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
            "5eb85ef312d68d379595f4475eeee1f6fb57cab16ba5ad15a944e3cf676c1ae6",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "a8ab7ccb4adf58f7f6591208b06f1ab66e2a50ece3b7fb5283861ff6773e48ae",
        ),
        (
            "feOrder",
            "9b9bf71ae4f94d3f6e425cb369c6af6da8b8ae094d0e0d1f2303d3fc02898b18",
        ),
        (
            "textX",
            "8c69d5cc4a3aba58f422f02eee9ce93d9f00e437efab94fae49fbd3e8fadb62a",
        ),
        (
            "textY",
            "d7924795a0e4780025d7f1677dc1203460a170afcacd33c7b5e75eb6176d8f67",
        ),
        (
            "textDx",
            "1e12a6baf62c9d8c13ac173b206cfb18792b01abe06dc2cbdf1c2d86bb89b4b0",
        ),
        (
            "textDy",
            "41486c58d7632aac45ba27f6d28e2bf5b56e55914760bf3b8fe5e2bd38ead4c8",
        ),
    ];
    let lights = [
        (
            "lightX",
            "25b887da924232a539a55ceded749f4f5f5709c91df09aa07f8b30e945e6f53b",
        ),
        (
            "lightY",
            "fd0af4c20b540a676960d5d665b88a7bcb58805b0a92fc4b94e8d902eda4cf2e",
        ),
        (
            "lightZ",
            "06bba3cce17b67f62772bd7f39c663351360119d34cef67d944b3451dd23eb35",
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
