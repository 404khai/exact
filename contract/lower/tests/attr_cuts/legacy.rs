use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "9cf287566f76ea2525ac3103669459b7035a1b5829b88b6b1c9d0eecae895aec",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "cca95303b2658f685df8268dd8b39d16689d4f48ff7e1e48eb308493d653fc43",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "d9a5428bec2b4f329fdbaa2e6032c3924360079af0923b48db048e34b7113a34",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "0f4648344bed194e258595edab34eebbdc882e9ea7ead1fd82cdcdced1761dd4",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "db884fbfe48a37d4dc78331be3a22eeea5db1319f64b78528e318b71ce6a8734",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "1940f6a874d04fc725e3121717c5752c30b102b26a4eda019d359066f3e685e0",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "cd755c04b2830870de6de0614dff6d8653fecb6609be7b9ae980be778c628bab",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "da77027b7c7c38025ed9d3718ac26b5c301ef3d444802cfdd1a8b9d169a64198",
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
            "795495cb7d2819cefe0a0440a135f0fb8f26484eaa720ed3511c31b77d9237b3",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "eb4781db2e1466dfde451d4835db6fce5c3f570a44763e2887acc9d36a025783",
        ),
        (
            "feOrder",
            "320f75e4270e124d97cb11a23456fcb191c40f0f3dd0c617f5e51e905315b82f",
        ),
        (
            "textX",
            "d42772abfa452d335244c0f65a7364790bbd8c288afa72b17272f4fce4bb6716",
        ),
        (
            "textY",
            "59d1b88765d11eb2b8704ea1fad05472bc5fc1df53b77aeec437eb6302cbb0fd",
        ),
        (
            "textDx",
            "9d4ead199d6a1c97b2f5864bd049969de0fe9f153eb6faf3a7de059f28bc23b8",
        ),
        (
            "textDy",
            "a7b044150c846c08b91c824fd4071b8f87b071649feab634f4581ceef78bf8ff",
        ),
    ];
    let lights = [
        (
            "lightX",
            "4fa9bf4f4bf78d2e77e1259554372d6d65a3a1ea81c7d896e5ba2a5cea5d7a85",
        ),
        (
            "lightY",
            "1c5f8fb93047a7d3927fbe29f9abd732057f10f6d9f83176e9fefc0598070e34",
        ),
        (
            "lightZ",
            "4d6977d90c172137458de7d9c3ce9820037d2f0ac45571545275a99a50a3a9b5",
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
