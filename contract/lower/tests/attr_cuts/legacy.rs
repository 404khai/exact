use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "2deb29607b0569e92724ed3cc6f44ce546d5bf37860aa87569e0df4800146a0c",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "25684264d359ce73635dccccb8149a387e7e8fc9121bec10a7ededc9cc746e4f",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "f4a9746348ae78cc43b077b3692015a3e2ee316a3df3f6803ea7b111e1ba97eb",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "1a863907e865a6ec4130a0e8e4201604160cb6d469b23582e9f1996e4cd2198b",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "80118216a032eb25acbe7e2247e3037cf2f977057691955de182c28bb9aaa1e1",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "51aa7dd7e1e190ea981e541621fe3f9416114104b4f5d3e7d7c717c9d891c44e",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "a07dbb420ea3f6b6cc0ee9b207a94d1ee9ac787e4ce5f633a32aa50596a8dbd3",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "4388deef691b6a9048925ceb986092d40fd6d659f03d7f71cfcbc6ea684635c2",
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
            "cd848aefab773a171b1353612388875a317d5e7c28150dd450b56ca4226153b2",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "982fcec47449c27746a0fb2701efb25b4aeddba826156c37995b33b13956e473",
        ),
        (
            "feOrder",
            "1a590f9860e9a82ef33019662fe5dc83b888362d87303888efbf62be0943649f",
        ),
        (
            "textX",
            "a56caa2b53e94c3389f9213cad2be8fc2382705afedf0ee9e924f879bf49aaa0",
        ),
        (
            "textY",
            "363a45c8fda00ca6cd41ce7089bcd5fcd71d71e8d43f6be9b1c3837b3527b49e",
        ),
        (
            "textDx",
            "fc2f1f497d32f915a1a2815c3b02344a75b4ba4649fa92c2af19b2830e50664b",
        ),
        (
            "textDy",
            "13cc88a89cfcd3c01297f923e31667b535bb1e22e9eec823e1007e03fe335d5f",
        ),
    ];
    let lights = [
        (
            "lightX",
            "15fe7f69206141880c6d8ba5e90775ab71a6471fd951c5a654294b12b9ec7f82",
        ),
        (
            "lightY",
            "e6151c95bf0794ad00002e8b89bf5a7b26311edd2b2648d97d3df97ac282b56f",
        ),
        (
            "lightZ",
            "18508f73da518e3a8dc1ed0e04ae32dca67b56a4d91f24bb84a2312d56bffb4d",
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
