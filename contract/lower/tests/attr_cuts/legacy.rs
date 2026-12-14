use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "e82852e975c2d40c534e9985cc3ae7a4681b4082a845307cdfd50f9fa97d9247",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "adea605b30eeb2a7b2b702b2e90ad7ab0107fe8d582a53cbd66eed81760c51ff",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "9eabfc62ffcc2647edac58fadd1e6ddebfdc364eb22562a4bfb25a68879244ae",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "7519d37b531000cd2d46e7ae99d58619b7550b1aa9cdac9dfe1d7395bed0e68e",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "2202e3f9290686d7608c2aa6d5d1b70c7a5feee3a87cbf6df3e8177112cdfd26",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "c9e54a052aaaf13507588b7effa9b2b1afa9f8f2b3d28f3f400e3cd955711058",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "839d01cccaad153ad5bffad138972022a58ddc9f5446a12df28f4b6358b12b5b",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "45a19c42e0e723e5ab4b6fc2f71e3aa93ac2fb7f7e99dacc1a8c90c29e8487bf",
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
            "a01a137e1277eed983e387839d29045c03c7a4f10d1831518b7bde90214ae54e",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "fa14369a69d6f986a690b59d0dba10d01ccd49352e0f57e4ddad751d1e8f8cbf",
        ),
        (
            "feOrder",
            "f0d1fde3f5a2498a4ddb120d27f297026bf3e03361d1aff241350af031e83caa",
        ),
        (
            "textX",
            "9b4d025b4df1c56d23a9ab36e07bab4e97b6bc14e0094492c411bd889bc3d1e8",
        ),
        (
            "textY",
            "32aa2d9929e126b97ca41591b5cbb2caaef0e7e40f5ea154dfa87b71e7cc422e",
        ),
        (
            "textDx",
            "51723130a34305ded71ca7011b1b17739d6e27a1ddc931c9fb10e55454e186a8",
        ),
        (
            "textDy",
            "92e54654ee7f572904af8198da2bad77b83e5b96812307f3749e73f4bcc52733",
        ),
    ];
    let lights = [
        (
            "lightX",
            "567db93430f767db7127c0c11b922cafef00e13c436e1a3c52c7291391a64dd9",
        ),
        (
            "lightY",
            "b1c06bef16a1ebdad6f011dfccea8a280e9c0e5f87df50289beee066bd3e4c31",
        ),
        (
            "lightZ",
            "461d05909ac3298916e4147ff66a23b6f7dcfe297164a8f39e5a9677de8675d1",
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
