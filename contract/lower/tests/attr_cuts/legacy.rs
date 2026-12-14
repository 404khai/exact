use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "364ed799e0883f2a250f211b7add9afae58baa635490ebddcb9b4ae4bbc4d163",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "708cc63cfb26800ecd53eab569cf117f7f7505c188e7443263e2ce8d2cc4b9a6",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "258a2065deca3f4077e43c5628490e58c3b5b6af3f80975570e1ea6bbb52ba9d",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "7bdac68eb6c4ec6c17980979e53ee01c668bf082ec6868d578bde9441e20cd3a",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "6e86ae743a1b040b226c0e7d7d5a5c307a907cca8b106ddd1063dd7e8012aaad",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "715ffed427222a329ca47c0d8f43f0b963ab25f680ce71e697632a1905f977bf",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "c19dc1e2b64ddd3d7f60e18b211f41a27606ba081342f25fa991c9bcac516795",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "09d7c78ed1c9e61139d0c1a94d18daf729bbb22a33ae1d7fe487e6c4155d3099",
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
            "5ec3fdf84f966e43682c1a455b4925094623341be33d722bab2ea2c98c794a33",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "7daf6834f5b05a336fa8aa482d7524ac9a9655c0ab1a0c600802d966d94a9cbd",
        ),
        (
            "feOrder",
            "dfd9d4b616f2db86081fa0fe0d3b95fd439caf1bbd4b960a6931b3c7528b2751",
        ),
        (
            "textX",
            "8e87e52fd62b6b84670cc7e8e3e5f0c5c2255ef81ff1fda319a253435b18cda6",
        ),
        (
            "textY",
            "bd57f0e71aec25036738bb229340fa43cea907ab7723adbb1595aa958152079b",
        ),
        (
            "textDx",
            "7ec1434dee6d055268dcede2361db36f61ed97f536b769cf1735e27f013de881",
        ),
        (
            "textDy",
            "cb5b258ce934ac5390470ea62e5d4fbd33331ce03b8f1e601acb28fca33effdf",
        ),
    ];
    let lights = [
        (
            "lightX",
            "a8c75e8bfa6bd6f1c6888bca91bae99697643248a15ef754bdcbd90756be0027",
        ),
        (
            "lightY",
            "ccf32e57c6f386a5b70886f46ef4163ffe55ccc5feda84e3e73284a8fd38ce83",
        ),
        (
            "lightZ",
            "7460672883c8599ad1ec12c61ce512c14741f4eb5097bae6692a196b1f6dc05d",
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
