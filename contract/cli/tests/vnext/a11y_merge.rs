//! Labels merged by `a11y-merge=true` (`LLP 1223.001` D4).

use super::exact_runner::{Event, Runner};
use super::{boot, view_id, EmptySource};
use exact_kernel_style::PropId;

/// A child hidden by a `display` or `aria-hidden` expression leaves the merged label
/// when hidden and rejoins it when shown.
#[test]
fn a11y_merge_label_follows_conditional_display_and_aria_hidden() {
    let display_src = r#"
component App:
  state shown = false
  action reveal:
    shown = !shown
  view:
    column:
      column background-color="-exact-secondary-background" role="status" aria-live="off" a11y-merge=true testId="flashcard":
        text "Question"
        text "Answer" display=(shown ? "flex" : "none")
      button "Reveal" press=reveal testId="Reveal"
"#;
    let (_p, mut r) = boot(display_src, EmptySource);
    let label = |r: &Runner<EmptySource>, id: &str| {
        r.kernel()
            .node_by_key(r.kernel().find_by_test_id(id)[0])
            .unwrap()
            .props
            .str(PropId::AccessibilityLabel)
            .map(str::to_owned)
    };
    assert_eq!(
        label(&r, "flashcard").as_deref(),
        Some("Question"),
        "a display-hidden answer must not enter the label"
    );
    let reveal = view_id(&r, "Reveal");
    r.dispatch(reveal, Event::Press).unwrap();
    assert_eq!(label(&r, "flashcard").as_deref(), Some("Question, Answer"));
    r.dispatch(reveal, Event::Press).unwrap();
    assert_eq!(label(&r, "flashcard").as_deref(), Some("Question"));

    let hidden_src = r#"
component App:
  state shown = false
  action reveal:
    shown = !shown
  view:
    column:
      column a11y-merge=true testId="flashcard":
        text "Question"
        text "Answer" aria-hidden=(!shown) testId="answer"
      button "Reveal" press=reveal testId="Reveal"
"#;
    let (_p, mut r) = boot(hidden_src, EmptySource);
    assert_eq!(label(&r, "flashcard").as_deref(), Some("Question"));
    let reveal = view_id(&r, "Reveal");
    r.dispatch(reveal, Event::Press).unwrap();
    assert_eq!(label(&r, "flashcard").as_deref(), Some("Question, Answer"));
    // The card reads the answer, so a screen reader must not stop on the text again.
    let answer = r.kernel().find_by_test_id("answer")[0];
    let answer = r.kernel().node_by_key(answer).unwrap();
    assert_eq!(
        answer.props.bool(PropId::AccessibilityElementsHidden),
        Some(true)
    );
    r.dispatch(reveal, Event::Press).unwrap();
    assert_eq!(label(&r, "flashcard").as_deref(), Some("Question"));
}

/// The merged label of a component called with a literal `display` is a constant, whatever type
/// its parameter has.
#[test]
fn a11y_merge_folds_a_literal_display_argument() {
    let plan = |ty: &str, display: &str| {
        let src = format!(
            r#"component App:
  view:
    column a11y-merge=true:
      text "Question"
      Answer(display="{display}")
component Answer(display: {ty}):
  view:
    column:
      text "Answer" display=display
"#
        );
        contract::compile(&src).unwrap().encode()
    };
    let choice = r#"enum<"flex", "none">"#;
    for (display, answers) in [("flex", 2), ("none", 1)] {
        let bytes = plan(choice, display);
        assert_eq!(bytes, plan("string", display));
        assert_eq!(bytes.windows(6).filter(|w| w == b"Answer").count(), answers);
    }
}
