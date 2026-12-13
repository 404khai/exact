use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "906fce9ceff69635bcda35ad5c171fa83ffdef445778653d76e60dfd50567ffa",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "1a03639940b7242a3cad399c9bd7983d2d049c92d0081c726f791dcd339888ab",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "9145c8fb057b4aac82081e14237e3d9482d255ff7233733be8589a57c6d898bb",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "37bf68d2a3b7d90ff73ae286a063e08eecb882aa915dc35fb2ae4502b59a3f5c",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "33cd2c26950203a7c9860b4037c52b28465c399ed35cfa3e83ac7aa446481e17",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "9091609e77212691b0a82576b02c72c5e5df8f24256c2111d43cb92ddf1db720",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "f58d559294a382e95a97ea1202c4498f98257ab4dea528d9d2627d0a970ecda0",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "4868a5d2bb02cf707d39792b6de01c1a91341ade008afb87f983a3374cd97d63",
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
            "ffc237181f491589a2e50363b804bc1372e669b7639b47e8f4cad47fbb8f29c5",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "ed291ec961c2e3d60978cb269187ad38f25b5d8073dcffca9929aa2987b7bca0",
        ),
        (
            "feOrder",
            "02d0d87374d58d4facec238e71e073a2de56747641bdca0ea416e3531afb646d",
        ),
        (
            "textX",
            "ea84a3cc21a63c2623d12def824b5775ab8d15b65037a00683bca155ba8d9c07",
        ),
        (
            "textY",
            "ae3d650480d6bdfa7d75b2d9e26eafbb8ff8cbab4f2a935aef8073d3188198bf",
        ),
        (
            "textDx",
            "bc252bd64647072bea87848fb0a7f5fca50d02313e223bb41df346b658ec7463",
        ),
        (
            "textDy",
            "83b4b3593a3e2fc3ced2a493f51247539c2e03cb8a12598a43d72ad9ee8ca708",
        ),
    ];
    let lights = [
        (
            "lightX",
            "16b04f979b478efb8a87355db841b5babc278dca179e3481c33f757ef29cd28c",
        ),
        (
            "lightY",
            "9fb5702748642436821345f5393b4e1d1c3ede97fceae96c05c75a659ebe5cdf",
        ),
        (
            "lightZ",
            "8ad6ed0120bfd10474186b4ca0491c1eadfc62138f81e4d556b7edbfff2bdbfe",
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
