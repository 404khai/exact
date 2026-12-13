use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "8d929eae6693debb7ef5d789b2d7342ae05d1e4b59fe370dead54697f7e012df",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "6620132181066f38e5d9914aed7d3e1f6e3e99c082570b694cc2722259d2afcb",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "ae2fd835fbd150ae195c28935471b997c23cf0dfd7c1306bce205348b51c793b",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "65b34f9e5c16a08a192e3c8cb21a2aeb8e6103ca4bacd8c0ad0319b76a5badda",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "3f67517fd0a59aa98b7b36055f9fbcfe3a79541f4ee77df389e9038b22f7d222",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "f5ba79af25593155c46498bfd5e7dc80b64e16ac9616a3758cdb05d9262d3d94",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "cf3f9feaba001505cdbff7273d17b37874659daa9e09196434d55c20a7bdfe74",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "2b976072f11943d1ec21534dc562912031a6239936394b7c1099d9b7cabd4dba",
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
            "d7bd917df2bc8438d9eecd4f4e630a3a036bb0cb05ccbde1d9c6d9f663d73623",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "c2f44e237e5fdc0a907dd38a8506f142b61359af37863bd68fc450edc582f330",
        ),
        (
            "feOrder",
            "722d3941dcbe454f7f23d1151b3b1105ad60dce54af975f2944ab9fdef3b2d52",
        ),
        (
            "textX",
            "3947a0e57527710bf19fdc2a8db9de9396fb8c0e0c67cd13991272784f5f268f",
        ),
        (
            "textY",
            "82523a9bec660bdbc8258a4e97eff52030992a6e3bceefd10a70e0fc6df7dfe9",
        ),
        (
            "textDx",
            "dfaad43803fee3b6f46b69c5f5fe2c50cee2c6eab2d14846ea420caf20ba72fc",
        ),
        (
            "textDy",
            "531ba18792d0b964294a49b3bd8f1465c55bc8628ab9f5711d8eaf12d934bc42",
        ),
    ];
    let lights = [
        (
            "lightX",
            "2c83a84b93e5e3cdee8d1836410bdc83ceeae22a3afefe5d5f86e316fd75b332",
        ),
        (
            "lightY",
            "d762501a35fc642c0357e26dc93e69e3c2d167fb2d9699f31bc3736b71d48abb",
        ),
        (
            "lightZ",
            "68f008844ed0b16adaccbaa6e68b443c7f8558614a7611523e250bf8a66284ed",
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
