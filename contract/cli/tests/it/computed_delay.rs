//! Compare a keyed retry with the same deadlines expressed as literal tasks.

use crate::exact_runner::{Kernel, Runner, Value};
use exact_plan::Plan;

fn boot(source: &str) -> Runner {
    let plan = contract::compile(source).unwrap();
    Runner::boot(
        Plan::decode(&plan.encode()).unwrap(),
        (),
        Kernel::with_monospace(),
        Default::default(),
        "/",
    )
    .unwrap()
}

const LADDER: &str = "component App
  state attempt = 0
  state log = \"\"
  action reconnect
    log = `${log}${attempt.toString()},`
    attempt = attempt + 1
  task sseRetry250 when attempt == 0 key=attempt
    after(250, reconnect)
  task sseRetry500 when attempt == 1 key=attempt
    after(500, reconnect)
  task sseRetry1000 when attempt == 2 key=attempt
    after(1000, reconnect)
  task sseRetry2000 when attempt == 3 key=attempt
    after(2000, reconnect)
  task sseRetry5000 when attempt == 4 key=attempt
    after(5000, reconnect)
  view
    text log testId=\"log\"
";

const COMPUTED: &str = "component App
  state attempt = 0
  state delayMs = 250
  state log = \"\"
  action reconnect
    let next = attempt + 1
    log = `${log}${attempt.toString()},`
    attempt = next
    delayMs = next == 1 ? 500 : (next == 2 ? 1000 : (next == 3 ? 2000 : (next == 4 ? 5000 : 0)))
  task sseRetry when attempt < 5 key=attempt
    after(delayMs, reconnect)
  view
    text log testId=\"log\"
";

#[test]
fn a_computed_delay_arms_at_the_deadlines_the_literal_ladder_does() {
    let mut ladder = boot(LADDER);
    let mut computed = boot(COMPUTED);
    for deadline in [250.0, 750.0, 1750.0, 3750.0, 8750.0] {
        assert_eq!(computed.timer_due_ms(), Some(deadline));
        assert_eq!(ladder.timer_due_ms(), Some(deadline));
        ladder.advance(deadline).unwrap();
        computed.advance(deadline).unwrap();
    }
    for runner in [ladder, computed] {
        assert_eq!(runner.timer_due_ms(), None);
        assert_eq!(runner.slot("log"), Some(&Value::str("0,1,2,3,4,")));
    }
}

#[test]
fn only_the_computed_task_uses_the_delay_table() {
    let plan = contract::compile(COMPUTED).unwrap();
    assert_eq!(plan.timers.len(), 1);
    assert_eq!(plan.timer_delays.len(), 1);
    assert_eq!(plan.timer_delays[0].timer.0, 0);
    assert_eq!(plan.timers[0].interval_ms, 0);
    assert!(plan.timers[0].once && plan.timers[0].keyed);
    let ladder = contract::compile(LADDER).unwrap();
    assert_eq!(ladder.timers.len(), 5);
    assert!(ladder.timer_delays.is_empty());
}

#[test]
fn a_computed_delay_that_reads_the_clock_is_refused() {
    for (input, via) in [
        ("performanceNow()", ""),
        ("later()", " through `fn later`"),
        ("delayMs", " through `delayMs`"),
    ] {
        let error = contract::compile(&format!(
            "fn later() -> number = performanceNow()
component App:
  state attempt = 0
  derive delayMs = later()
  action reconnect:
    attempt = attempt + 1
  task retry when attempt < 5 key=attempt:
    after({input}, reconnect)
  view:
    text attempt.toString()
",
        ))
        .unwrap_err();
        assert_eq!(error.id, "analyze-task-delay-clock");
        assert!(
            error
                .message
                .contains(&format!("reads `performanceNow()`{via}.")),
            "{}",
            error.message
        );
    }
}

#[test]
fn a_computed_delay_that_is_not_a_number_is_refused() {
    let error = contract::compile(
        "component App
  state delayMs = \"250\"
  state attempt = 0
  action reconnect
    attempt = attempt + 1
  task retry when attempt < 5 key=attempt
    after(delayMs, reconnect)
  view
    text attempt.toString()
",
    )
    .unwrap_err();
    assert_eq!(error.id, "type-timer");
    assert_eq!(error.message, "a task needs a number of milliseconds");
}

#[test]
fn computed_delay_requires_a_gated_or_keyed_one_shot_on_decode() {
    use exact_plan::{table_id, PlanError};
    let plan = contract::compile(COMPUTED).unwrap();
    assert!(matches!(
        Plan::decode_admitted::<{ table_id::BASE_MASK }>(&plan.encode()),
        Err(PlanError::UnadmittedTable {
            id: table_id::TIMER_DELAYS,
            ..
        })
    ));
    let reject = |change: fn(&mut Plan)| {
        let mut invalid = plan.clone();
        change(&mut invalid);
        assert_eq!(
            Plan::decode(&invalid.encode()),
            Err(PlanError::TimerDelay { timer: 0 })
        );
    };
    reject(|p| p.timers[0].once = false);
    reject(|p| {
        p.timers[0].gated = false;
        p.timers[0].keyed = false;
    });
    reject(|p| p.timers[0].interval_ms = 1);
    reject(|p| p.timer_delays.push(p.timer_delays[0].clone()));
}
