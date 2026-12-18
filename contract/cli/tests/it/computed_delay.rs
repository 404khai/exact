//! @ref LLP 1092 D8 — `after(expr, action)` on a gated or keyed task: the
//! delay is read when the task arms and when its key changes, so one task
//! replaces the ladder of literal timers a bounded backoff needs today.

use crate::exact_runner::{DataError, DataSource, Kernel, Runner};
use exact_plan::Plan;

struct NoData;
impl DataSource for NoData {
    fn query(
        &mut self,
        source: &str,
        _: &[exact_plan::Value],
    ) -> Result<exact_plan::Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}

fn boot(source: &str) -> Runner<NoData> {
    let plan = contract::compile(source).unwrap();
    Runner::boot(
        Plan::decode(&plan.encode()).unwrap(),
        NoData,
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

/// The sugar keeps the ladder's timeline: the second form arms at exactly the
/// deadlines the five literal tasks do, and fires the same count.
#[test]
fn a_computed_delay_arms_at_the_deadlines_the_literal_ladder_does() {
    let mut ladder = boot(LADDER);
    let mut computed = boot(COMPUTED);
    let mut deadlines = Vec::new();
    for _ in 0..5 {
        assert_eq!(computed.timer_due_ms(), ladder.timer_due_ms());
        deadlines.push(computed.timer_due_ms().unwrap());
        ladder.advance(ladder.timer_due_ms().unwrap()).unwrap();
        computed.advance(computed.timer_due_ms().unwrap()).unwrap();
    }
    assert_eq!(deadlines, vec![250.0, 750.0, 1750.0, 3750.0, 8750.0]);
    assert_eq!(ladder.timer_due_ms(), None);
    assert_eq!(computed.timer_due_ms(), None);
}

#[test]
fn the_computed_delay_is_one_plan_row_read_when_the_task_arms() {
    let plan = contract::compile(COMPUTED).unwrap();
    assert_eq!(plan.timers.len(), 1);
    assert!(plan.timers[0].computed_delay);
    assert_eq!(plan.timers[0].interval_ms, 0);
    assert!(plan.timers[0].once && plan.timers[0].keyed);
    let ladder = contract::compile(LADDER).unwrap();
    assert_eq!(ladder.timers.len(), 5);
    assert!(ladder.timers.iter().all(|t| !t.computed_delay));
}

#[test]
fn a_computed_delay_that_reads_the_clock_is_refused() {
    let error = contract::compile(
        "component App
  state attempt = 0
  derive delayMs = performanceNow()
  action reconnect
    attempt = attempt + 1
  task retry when attempt < 5 key=attempt
    after(delayMs, reconnect)
  view
    text attempt.toString()
",
    )
    .unwrap_err();
    assert_eq!(error.id, "analyze-task-delay-clock");
    assert!(
        error.message.starts_with(
            "`task retry`'s computed `after` delay reads `performanceNow()` through `delayMs`"
        ),
        "{}",
        error.message
    );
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
