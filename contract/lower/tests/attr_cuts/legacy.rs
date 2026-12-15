use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "ef271f256dabcbd69b3df349dd99e2942faf56c36d1078235bb96b818e7eaa57",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "da622923851b4b0ca2c2a90ed1e57f3469baa4fd917129cd7c222b353718fe81",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "6960a8dabc497d4aa35455d2af681e6ae1246e638be6e1ffb6f40304eb9110cc",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "79c4a32e419d4a5ec623fb49b4eb3feed83b27303535039aaa85866227c70bb6",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "d3608a7aacc0c0916b20089eb52a520f6ae0c1e76bb0663c709dc712a91232f1",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "742c8a16890998d33c0a96431391219e99af15aacbafa087566d52f49559c1fc",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "1ce3289cafac0accefa30524e0daf7b56a6d87c7e6a3bd7d88a8d5b36a3162b3",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "886055af4a72283771016f47ef7fc21a1a7858a88c6ffab357a4654e8aa4acef",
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
            "bc19eca4f171fd277f00cf8e61577ce7419bc766af713abae6926c19c04a8a5c",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "16a220e755f1a714c85f77a9a0ed0fe675eafc6c3148b182827b32ab0ec7e8b8",
        ),
        (
            "feOrder",
            "58df4f0f510ace5e7be7d363c557a1dbf3a7e128ddef4ff32328476e4b70bead",
        ),
        (
            "textX",
            "a6556bcc744714183104968b651c30764ee61526d549c79bee33ee7c61ee4395",
        ),
        (
            "textY",
            "775fe44fc65249510ae53a605879779317ec6f3213939ec67c0765e34936cff3",
        ),
        (
            "textDx",
            "aed696486e76d18b56add2e3414a9677c1f4aef92f49e3fb7e5133ce100a4a07",
        ),
        (
            "textDy",
            "6f8804540e6830799cf197c4be10b2494cfcde7e5fbacebf83514a9b969568ff",
        ),
    ];
    let lights = [
        (
            "lightX",
            "f5a650096104092d397e4fbd9c4f65234f2cc1a9af08a9d3bc7188cb7e34296d",
        ),
        (
            "lightY",
            "5c7ee6fa069896a0ef75cf6a0fc3a6b2b42cae9be9a2407a7746cdd3cd99fa1b",
        ),
        (
            "lightZ",
            "a9f6065be534771b5abcf0a266deb54fcef164c21a84cc5cb0a001dc76aa125d",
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
