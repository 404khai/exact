#![cfg(exact_native)]
use exact_apple_session::Session;
use exact_engine_api::{Answered, Engine, Event, Metrics, Platform, Question, Verdict};
use exact_scene::{NativeEvent, Target};
struct Measure;
impl Platform for Measure {
    fn measure(&self, text: &str, size: f32, width: f32) -> Metrics {
        Metrics {
            width: (text.len() as f32 * size / 2.).min(width),
            height: size,
            baseline: size * 0.8,
        }
    }
}
fn boot(source: &str) -> Session {
    let plan = contract::compile(source).unwrap();
    let mut s =
        Session::boot::<true>(&plan.encode(), 1, 390., 844., 17., Box::new(Measure)).unwrap();
    assert!(s.open("/"));
    s
}
fn target(s: &mut Session, id: &str) -> Target {
    let e = s.engine().unwrap();
    let Answered::Node(Some(node)) = e.sync(Question::Find { test_id: id.into() }).unwrap() else {
        panic!("target {id}")
    };
    let tables = e.engine.project_tables().unwrap().unwrap();
    let n = tables
        .items
        .iter()
        .find(|i| i.node.node == node)
        .unwrap()
        .node;
    Target::new(1, node, n.generation)
}
fn post(s: &mut Session, target: Target, kind: NativeEvent, request: u64) -> Verdict {
    let e = s.engine().unwrap();
    assert_eq!(
        e.post(Event::Native {
            target,
            kind,
            request,
            value: String::new()
        }),
        Verdict::Queued
    );
    e.run()
}
#[test]
fn activation_close_and_cancel_use_authored_handlers_and_refuse_stale_input() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/apple-alerts/app.contract"),
    )
    .unwrap();
    let mut s = boot(&source);
    let action = target(&mut s, "remove");
    let dialog = target(&mut s, "alert");
    assert_eq!(
        post(&mut s, action, NativeEvent::Activate, 1),
        Verdict::Accepted
    );
    assert!(s
        .engine()
        .unwrap()
        .turns(0)
        .last()
        .unwrap()
        .writes
        .iter()
        .any(|w| w.slot == "chosen" && w.value == "\"remove\""));
    assert_eq!(
        post(&mut s, dialog, NativeEvent::Close, 2),
        Verdict::Accepted
    );
    assert!(s
        .engine()
        .unwrap()
        .turns(0)
        .last()
        .unwrap()
        .writes
        .iter()
        .any(|w| w.slot == "closes" && w.value == "1"));
    let stale = Target {
        generation: action.generation + 1,
        ..action
    };
    assert_eq!(
        post(&mut s, stale, NativeEvent::Activate, 3),
        Verdict::Dropped
    );
    let mut s=boot("component App\n  state cancels = 0\n  action cancel\n    cancels = cancels + 1\n    preventDefault()\n  view\n    column\n      dialog id=\"sheet\" cancel=cancel testId=\"sheet\"\n        text \"Sheet\"\n");
    let dialog = target(&mut s, "sheet");
    assert_eq!(
        post(&mut s, dialog, NativeEvent::RequestClose, 4),
        Verdict::Accepted
    );
    let d = s.engine().unwrap().engine.native_decision();
    assert_eq!((d.request, d.allowed), (4, 0));
    assert!(s
        .engine()
        .unwrap()
        .turns(0)
        .last()
        .unwrap()
        .writes
        .iter()
        .any(|w| w.slot == "cancels" && w.value == "1"));
}
#[test]
fn a_switch_presents_on_uikit_and_a_toggle_reaches_its_change_handler() {
    use exact_scene::{state, Authored, Host, Snapshot};
    let mut s = boot("component App\n  state on = false\n  action toggle(v: bool)\n    on = v\n  view\n    column\n      input type=\"checkbox\" switch checked=on change=toggle aria-label=\"Wi-Fi\" testId=\"wifi\"\n");
    let mut held = Snapshot::default();
    let first = s.engine().unwrap().take_revision().unwrap().unwrap();
    first.presentable(Host::Uikit).unwrap();
    held.apply(&first).unwrap();
    let h = first.header;
    let ack = exact_engine_api::Acknowledgement::new(h.session, h.revision, h.generation);
    assert_eq!(s.engine().unwrap().acknowledge(ack), Verdict::Accepted);
    let wifi = target(&mut s, "wifi");
    let checked = |held: &Snapshot| {
        held.row::<Authored>(wifi.node)
            .is_some_and(|(row, _)| row.state & state::CHECKED != 0)
    };
    assert!(!checked(&held));
    let e = s.engine().unwrap();
    for kind in [NativeEvent::ControlInput, NativeEvent::ControlChange] {
        let value = "true".into();
        let toggle = Event::Native {
            target: wifi,
            kind,
            request: 0,
            value,
        };
        assert_eq!(e.post(toggle), Verdict::Queued);
        assert_eq!(e.run(), Verdict::Accepted);
    }
    let turns = e.turns(0);
    let writes = &turns.last().unwrap().writes;
    assert!(writes.iter().any(|w| w.slot == "on" && w.value == "true"));
    let next = e.take_revision().unwrap().unwrap();
    next.presentable(Host::Uikit).unwrap();
    held.apply(&next).unwrap();
    assert!(checked(&held));
}
