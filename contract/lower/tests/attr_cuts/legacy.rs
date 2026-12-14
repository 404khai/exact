use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "f96890281a3bf4ad6e059a365601fec7b2350a9be9a4770a036fba9667fe3b30",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "7cd92e99f2f0f112297e7d3cba78d98d200c1ea3cda1d98c4e7be658fc6ee693",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "0df7e069fdbac71f0609dcf2c9dbda8e787a9db76012ed510022a4e10908334c",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "15db0209780e8be6c4c9f4e5aa4fcdd43fc071e3f3c3ed7b09dd9f26e103573f",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "1e266cbb64af6e2fa4336a521eb16813f7ed03ec2113c037de6af21077ebf27c",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "e8919857aed89d35583878a88fc9da397e2335cb4f156e1d6245e6041fb3fcd4",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "42ce39441f60573010b5f93b5a5eba7668fc1f9a8981130b9e85b8504a06dde5",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "a235e8c2476f5aa532309de35284daae3299f60e6aa77f64a61f2728cb099e18",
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
            "6c89d9f3bcc338e8f9e23b31ecbfefdaeb95f9e39ed31a07ed87eb87f4d6c487",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "1d7443af6c718989f1257d04f40e4e52628e441e4794d332fe73ff6e545588d8",
        ),
        (
            "feOrder",
            "031c65ed20bbdad0c1da13b9a7e3cdc68111e77acab99575b0a625efee00d7d1",
        ),
        (
            "textX",
            "4aa0a19a8351245497b567cd0ec0f8eb9d7f924bf84e0ea5a0be007f3ede87d2",
        ),
        (
            "textY",
            "fc7434fd05464043b9987aeec7a8ae42aaa547b1c0f19a0ad667ae81a0ca03fd",
        ),
        (
            "textDx",
            "2f64212dd4552fd804b054ff1bdf25a5c8d6854aa03c0b3d7a57b5e2a725fb5a",
        ),
        (
            "textDy",
            "2ad5973d0e8d94170697821a0bab2b5b7ba39dfafba280299dc6f75348a0a461",
        ),
    ];
    let lights = [
        (
            "lightX",
            "2fc074547c7eb93f455ddb8ba7b9775f2042534fc7ca86ab6f74def10b0a3b1f",
        ),
        (
            "lightY",
            "3cc75d157d7894b4e08693edf86bb42dd15be5eb3d12f0431dc8b619be5a5248",
        ),
        (
            "lightZ",
            "4e3e868951df5f68298912914f1e2d45d42c92295fe733c8f2d575879d5eb7c6",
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
