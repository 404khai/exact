use super::*;
use crate::{boot_linked, Constraints, PlanRef, DYNAMIC};

const UPDATE: &str = r#"component App:
  state tick = 0
  state label = "start"
  action observe:
    tick = tick + 1
  action redraw:
    label = "changed"
  task joined mount:
    every(10, observe, wait=update)
  task normal mount:
    after(12, redraw)
  view:
    text `${label} ${tick}`
"#;

#[test]
fn appkit_admits_only_the_update_wait() {
    let plan = contract::compile(UPDATE).unwrap();
    let report = DYNAMIC.admit_appkit(&plan).unwrap();
    assert!(report.missing.is_empty(), "{:?}", report.missing);
    assert_eq!(report.used.get("timers.wait.2"), Some(&1));
    for wait in ["frame", "scrollend", "idle"] {
        let other =
            contract::compile(&UPDATE.replace("wait=update", &format!("wait={wait}"))).unwrap();
        assert!(
            !DYNAMIC.admit_appkit(&other).unwrap().missing.is_empty(),
            "{wait}"
        );
    }
    for host in [
        crate::AdmissionHost::Portable,
        crate::AdmissionHost::UIKit,
        crate::AdmissionHost::AndroidCanvas,
    ] {
        assert_eq!(
            DYNAMIC
                .admit_on(host, &plan, |_, _| {})
                .unwrap()
                .missing
                .get("timers.wait.2"),
            Some(&1)
        );
    }
}

fn mounted() -> crate::Session<true, { u32::MAX }> {
    let plain = contract::compile(&UPDATE.replace(", wait=update", "")).unwrap();
    let mut session = boot_linked::<true, { u32::MAX }>(
        &plain,
        1,
        Constraints::new(320 * 64, 240 * 64),
        "/",
        0.,
        DYNAMIC,
    )
    .unwrap();
    // Isolate the scheduler from the build host's admission rules.
    PlanRef::make_mut(&mut session.plan).timers[0].wait = 2;
    session
}

#[test]
fn virtual_advance_observes_every_nominal_beat_even_with_a_frozen_revision() {
    let mut session = mounted();
    let _frozen = session.take_revision().unwrap();
    assert!(session.visit_due(100., |session, at, _| {
        session.advance(at - session.now()).unwrap();
        session.run_due().unwrap();
        true
    }));
    assert_eq!(session.slot_by_name("tick"), Some(&Value::Number(10.)));
    assert_eq!(session.due(), Some((110., crate::Due::Timer(0))));
}

#[test]
fn update_wait_tracks_pending_and_in_flight_layout_without_holding_other_timers() {
    let mut session = mounted();
    assert_eq!(
        session.due_for_clock(true),
        Some((12., crate::Due::Timer(1)))
    );
    session.advance(15.).unwrap();
    let start = session.take_revision().unwrap();
    assert!(
        session.visit_clock_due(15., true, true, |session, at, due| {
            assert_eq!((at, due), (12., crate::Due::Timer(1)));
            assert_eq!(
                session.run_due_at(true, 15.).unwrap(),
                [exact_plan::SlotsId(1)]
            );
            true
        })
    );
    assert_eq!(session.due_for_clock(true), None);
    assert!(session.run_due_at(true, 15.).unwrap().is_empty());
    session.acknowledge(start.epoch).unwrap();
    assert!(session.run_due_at(true, 15.).unwrap().is_empty());
    let changed = session.take_revision().unwrap();
    assert!(session.run_due_at(true, 15.).unwrap().is_empty());
    session.acknowledge(changed.epoch).unwrap();
    assert_eq!(
        session.run_due_at(true, 15.).unwrap(),
        [exact_plan::SlotsId(0)]
    );
    assert_eq!(session.due(), Some((20., crate::Due::Timer(0))));
    let observed = session.take_revision().unwrap();
    session.acknowledge(observed.epoch).unwrap();
    session.advance(5.).unwrap();
    assert_eq!(
        session.run_due_at(true, 20.).unwrap(),
        [exact_plan::SlotsId(0)]
    );
}
