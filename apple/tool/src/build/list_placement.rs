//! The UIKit consumer of windowed lists' placement requests (LLP 1172.002.001),
//! linked only into a product whose list opens at or follows its end (P9).
use super::*;

/// Concrete overloads that outrank the no-op stubs in the applier and the reports.
pub(super) const HOOKS: &str = "\
@MainActor @inline(__always) func enableListPlacement(_ session: UnsafeMutableRawPointer) { let scale = UITraitCollection.current.displayScale; exact_session_place_lists(session, scale > 0 ? 1 / Double(scale) : 0) }
@MainActor @inline(__always) func noteListPlacementsHook(_ view: SessionView, _ revision: Revision) { view.noteListPlacements(revision.presented) }
@MainActor @inline(__always) func applyListPlacementsHook(_ view: SessionView) { view.applyListPlacements() }
@MainActor @inline(__always) func beginListGestureHook(_ view: SessionView, _ scroll: UIScrollView) { view.beginListGesture(scroll) }
@MainActor @inline(__always) func resumeListPlacementsHook(_ view: SessionView, _ scroll: UIScrollView) { view.resumeListPlacements(scroll) }
";

/// Whether the product links the consumer. Only a captured session answers a
/// request: a product with images or the image worker does not yet, and refuses
/// a list that starts at its end. The resident host opens it at its start.
pub(super) fn select(
    plan: &exact_plan::Plan,
    captured: bool,
    companion: bool,
    resident: bool,
    sources: &mut Vec<PathBuf>,
) -> crate::Result<bool> {
    if !exact_core_plan::lists::places(plan) {
        return Ok(false);
    }
    let consumer = captured && !companion && !resident;
    if !consumer && !resident && exact_core_plan::lists::starts_at_end(plan) {
        return Err("list.window-policy: a product with images does not yet place a list at its end; use scroll-start=\"start\" and scrollFollowEnd=true".into());
    }
    if consumer {
        sources.push(root().join("apple/list-placement/ListPlacement.swift"));
    }
    Ok(consumer)
}

/// The session entries the consumer calls, under the captured family's prefix.
pub(super) fn emit(prefix: &str, header: &mut String, swift: &mut String) {
    *header += &format!(
        "bool {prefix}placed(void *, uint64_t, uint32_t, const ExactSceneTarget *, uint32_t, uint32_t, uint32_t, double, double, bool);\nvoid {prefix}place_lists(void *, double);\n"
    );
    *swift += &format!(
        "let exact_session_placed = {prefix}placed\nlet exact_session_place_lists = {prefix}place_lists\n"
    );
    *swift += HOOKS;
}

#[cfg(test)]
mod tests {
    fn plan(list: &str) -> exact_plan::Plan {
        contract::compile(&format!(
            "component App\n  view\n    list virtualized=true listStyle=\"none\" height=200 {list}\n      for i in range(40) key=i\n        row height=40\n          text `Row ${{i}}`\n"
        ))
        .unwrap()
    }

    #[test]
    fn only_a_list_that_opens_at_or_follows_its_end_links_the_consumer() {
        for (list, places) in [
            ("", false),
            ("scrollFollowEnd=true", true),
            ("scroll-start=\"end\"", true),
        ] {
            let mut sources = Vec::new();
            let selected = super::select(&plan(list), true, false, false, &mut sources).unwrap();
            assert_eq!(selected, places, "{list}");
            assert_eq!(
                sources
                    .iter()
                    .any(|s| s.ends_with("apple/list-placement/ListPlacement.swift")),
                places
            );
            assert_eq!(
                crate::selection::native_hints(&plan(list)),
                places,
                "{list}"
            );
        }
        let hello = contract::compile(include_str!("../../../../apps/hello/app.contract")).unwrap();
        assert!(!super::select(&hello, true, false, false, &mut Vec::new()).unwrap());
    }

    #[test]
    fn a_product_without_the_consumer_refuses_a_list_that_starts_at_its_end() {
        let end = plan("scroll-start=\"end\"");
        let refused = super::select(&end, true, true, false, &mut Vec::new()).unwrap_err();
        assert!(
            refused.to_string().contains("list.window-policy"),
            "{refused}"
        );
        let follow = plan("scrollFollowEnd=true");
        assert!(!super::select(&follow, true, true, false, &mut Vec::new()).unwrap());
        assert!(!super::select(&end, true, false, true, &mut Vec::new()).unwrap());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn seeded_late_gesture_callbacks_cannot_move_a_recycled_list() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("main.swift");
        let harness = include_str!("../../tests/list/Placement.swift");
        let hooks = super::HOOKS
            .lines()
            .filter(|line| line.contains("Hook("))
            .collect::<Vec<_>>()
            .join("\n");
        let host =
            include_str!("../../../list-placement/ListPlacement.swift").replace("import UIKit", "");
        std::fs::write(&script, format!("{harness}\n{hooks}\n{host}")).unwrap();
        let output = std::process::Command::new("xcrun")
            .args(["swift", "-swift-version", "6", "-warnings-as-errors"])
            .arg(script)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn the_hooks_call_the_captured_entries() {
        let (mut header, mut swift) = (String::new(), String::new());
        super::emit("exact_clock_shown_", &mut header, &mut swift);
        assert!(header.contains("bool exact_clock_shown_placed(void *, uint64_t, uint32_t, const ExactSceneTarget *, uint32_t, uint32_t, uint32_t, double, double, bool);"));
        assert!(swift.contains("let exact_session_place_lists = exact_clock_shown_place_lists\n"));
        assert!(swift.contains(
            "func applyListPlacementsHook(_ view: SessionView) { view.applyListPlacements() }"
        ));
    }
}
