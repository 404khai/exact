//! The captured corpus observations and typed refusals (LLP 1177 §3).
//! Kept separate from CLI integration tests so the gate can run them alone.

#[path = "support/core_runner.rs"]
pub(crate) mod exact_runner;

#[path = "it/corpus.rs"]
mod corpus;

#[path = "read_after_write.rs"]
mod read_after_write;

#[path = "control_names.rs"]
mod control_names;

#[path = "behavior/conditional_attribute_selection.rs"]
mod conditional_attribute_selection;

#[path = "../../tests/account.rs"]
mod account;

#[path = "behavior/duo_lab.rs"]
mod duo_lab;

#[test]
fn conditional_description_uses_the_runner_region_links() {
    use exact_engine_api::{Engine, Viewport};
    let plan = contract::compile(
        r#"component App:
  state shown = true
  view:
    view:
      if shown:
        dl:
          dt:
            text "Day"
          dd:
            text "24 h"
"#,
    )
    .unwrap();
    let viewport = Viewport {
        width: 200.,
        height: 100.,
        font: 16.,
    };
    let mut engine = exact_runner::from_plan_viewport(plan, 1, viewport).unwrap();
    engine.open("/").unwrap();
}
