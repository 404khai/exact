use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "7f31e4783568c752b5bdcb4f28588f6eb1d282e161da93b5ce4b16aaf4cdc616",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "289296cdc0e09393edec3a4970d192b6ceddcd65537e762de10c736b77657809",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "f21e25a19a904f1db5c9c66b4e66fcc482f12d53954f08efb31df921fcf3bbbf",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "91e92545fcf847199645e09da2c81e718f6b81eb949c865be56faa53265e8ac5",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "cea428474ac303fcae42ffc0e7e4de925b880ce267da47448594fcafc2dc8b87",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "01924b77bd5573aeb11089528efc17c942cfe358658d0e68d226b0c14eb3a97e",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "962c459fceebeb9afe42b448bae8e5161abbc459ca0d58c02cc45b95297fd36a",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "3294518ad23d1aa2486812494b16b8104b52c757815bc03851d0db19e9bf4d94",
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
            "b03aff4c065ae2f7f2f40a238941d67264396f7f5695500e0d2304b6808e6360",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "f4c0938bbed2e757290a0f3d050380996dc1bc7baaeb24a66ca28758b1514997",
        ),
        (
            "feOrder",
            "6aa0a30089ae88cc387065465034615136ddcccfaa97fa559aa7d45f598eccfb",
        ),
        (
            "textX",
            "06bf443ae5131d06a1a87e9d8aa4a3e2108b5d2e67615d561c475bff24261473",
        ),
        (
            "textY",
            "574e03573b762e9c3cd74a45b37e6f7d7d79fa209752d720ca1245ce56e3621d",
        ),
        (
            "textDx",
            "fc82cd933f3d9ea90bd1ab3b6562656211ed26f9104de3a63913b1f8f681bb8c",
        ),
        (
            "textDy",
            "37d6e009a68f0457550ee88ba874267e5251073e4bd949de60b3b995b4e31f39",
        ),
    ];
    let lights = [
        (
            "lightX",
            "e8f184347005305b22ad763178ecd1a3763a833e89d293862faf22be0464c6d9",
        ),
        (
            "lightY",
            "dde30f269084710f70441ac5f3e30e86f61e87d7588c9fa55606c362f729c482",
        ),
        (
            "lightZ",
            "f1233cbf74074486021e9273196249083634f32ffe40525631a44667af1b2df7",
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
