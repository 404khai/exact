#![cfg(target_os = "macos")]

//! Automated iOS Simulator regression test for modal `.pageSheet` container bounds propagation
//! (`apple/swift/Navigation.swift`, `apple/swift/ModalPresent.swift`, `apple/swift/App.swift`).
//!
//! Builds a probe `.app` bundle compiling production `Navigation.swift`, `ModalPresent.swift`,
//! and `SceneContent` inside a real `UIWindowScene` on an owned simulator and verifies:
//! A separate push case checks initial installation, split collapse, live pushes and late callbacks.
//! 1. Presenting a `.pageSheet` modal triggers `exact_session_set_modal_bounds` with the actual
//!    presented sheet content bounds, followed by `take()`.
//! 2. Resizing the modal `SceneContent` (simulating a detent drag / container resize) reports
//!    the updated live bounds to `exact_session_set_modal_bounds` and triggers `take()`.
//! 3. Repeating layout at the same bounds is a P1 no-op (no duplicate FFI call).
//! 4. `.fullScreen` modals do NOT call `exact_session_set_modal_bounds`.
//! 5. Dismissing the modal clears `modals.reportedBounds` so re-presenting reports fresh bounds.
//! 6. Paired W1 negative controls (disabling `scheduleModalBoundsSync()` and disabling
//!    `sceneContentDidLayoutHook(host, self)` in `SceneContent.layoutSubviews`) MUST fail.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use exact_apple_tool::simulator::Simulator;
use exact_apple_tool::Failure;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

const MODAL_BOUNDS_HARNESS: &str = concat!(
    r##"
import Foundation
import UIKit

enum ScenePresentation: UInt32 { case push = 0, sheet = 1, fullscreen = 2, inspector = 4 }
final class DraggingSheet: UINavigationController {
  var dragging = true
  override var isBeingDismissed: Bool { dragging || super.isBeingDismissed }
}
enum SceneTable: UInt32 { case paintorder = 1 }

struct ExactSceneHeader { var whole: UInt32 = 0 }
struct ExactSceneEntry {
  var visit: UInt64 = 0
  var node: UInt32 = 0
  var outlet: UInt32 = 0
  var order: UInt32 = 0
  var presentation: UInt32 = 0
  var route: UInt32 = 0
  var modal_group: UInt32 = 0
  var column: UInt32 = 0
  var backGuarded: Bool = false
  var stackOrder: UInt32 { order }
}

struct ProbeNode { let generation: UInt32 }
final class Snapshot {
  var generation: UInt32 = 1
  func node(_ id: UInt32) -> ProbeNode? { ProbeNode(generation: generation) }
  var header = ExactSceneHeader()
  var all: [UInt32] = []
  var entries: [ExactSceneEntry] = []
  func place(_ id: UInt32) -> Int? { all.firstIndex(of: id) }
}

final class BoundsRecorder {
  var calls: [(group: UInt32, width: Float, height: Float)] = []
  var returnStatus: Int32 = 1
  var backs = 0
}

func exact_session_set_modal_bounds(
  _ raw: UnsafeMutableRawPointer?, _ group: UInt32, _ width: Float, _ height: Float
) -> Int32 {
  guard let raw else { return -1 }
  let rec = Unmanaged<BoundsRecorder>.fromOpaque(raw).takeUnretainedValue()
  rec.calls.append((group, width, height))
  return rec.returnStatus
}
func exact_session_dismiss_modal(_ raw: UnsafeMutableRawPointer?, _ visit: UInt64, _ count: UInt32) -> Bool { true }
func exact_session_back(_ raw: UnsafeMutableRawPointer?) -> Bool {
  guard let raw else { return false }
  Unmanaged<BoundsRecorder>.fromOpaque(raw).takeUnretainedValue().backs += 1
  return true
}

@MainActor @inline(__always)
func layoutSearchPanes(_ host: SessionView) {}
func searchSidebar(_ host: SessionView, _ outlet: UInt32, _ frame: CGRect) -> CGRect { frame }
func sceneContentDidLayoutHook(_ view: SessionView, _ content: UIView) {
  if let c = content as? SceneContent { view.sceneContentDidLayout(c) }
}
@MainActor @inline(__always)
func scheduleModalBoundsSyncHook(_ view: SessionView) {
  view.scheduleModalBoundsSync()
}

final class SessionView: UIView {
  var session: UnsafeMutableRawPointer?
  var snapshot: Snapshot?
  var views: [UInt32: UIView] = [:]
  var navigation: [UInt32: UINavigationController] = [:]
  var controllers: [UInt64: UIViewController] = [:]
  let modals = ModalChain()
  var routeDetents: [UInt32: [UISheetPresentationController.Detent]] = [:]
  var entryByNode: [UInt32: ExactSceneEntry] = [:]
  var installing = false
  var departingLayers: Set<CALayer> = []
  var pendingPops: [UInt32: UIViewController] = [:]
  var pendingModalPops: Set<UInt32> = []
  var pendingBarHidden: [UInt32: Bool] = [:]
  var pendingModalBarHidden: [UInt32: Bool] = [:]
  var interactiveReconcileOutlets: [UInt32: ObjectIdentifier] = [:]
  var interactiveReconcileModals: [UInt32: ObjectIdentifier] = [:]
  var interactiveDivergedNavs: [ObjectIdentifier: ObjectIdentifier] = [:]
  var interactiveChromeCoords: [ObjectIdentifier: ObjectIdentifier] = [:]
  var interactiveDriver: UIPercentDrivenInteractiveTransition?
  var interactiveAnimator: InteractivePopAnimator?
  var takeCount = 0
  var refused: String?

  func take() { takeCount += 1 }
  var posts = 0
  func runPosted() { posts += 1 }
  func sessionError() -> String { "err" }
  func refuse(_ msg: String) { refused = msg }
  func worked(_ name: String, _ id: UInt32) {}
  func placement(_ id: UInt32) -> (UIView, CGRect)? { nil }
  func mountOrder(_ ids: [UInt32]) -> [UInt32] { ids }
  func accessibleContent(_ root: UInt32?) -> [Any] { [] }
  func declaredRouteDetents(_ route: UInt32, visit: UInt64) -> [UISheetPresentationController.Detent]? { nil }
  func publishWindowActivity() {}
  func drainWindowIntents() {}
  func syncSplitColumns(
    _ outlet: UInt32, _ entries: [ExactSceneEntry],
    _ build: (ExactSceneEntry) -> UIViewController,
    _ makeNav: (UInt32) -> UINavigationController
  ) -> Bool { false }
  var columns = 1
  func splitColumnCount(_ outlet: UInt32) -> Int { columns }
  func layoutSplitColumns(_ outlet: UInt32) {}
  func splitColumnNavs() -> [UINavigationController] { [] }
  func splitColumnOwner(_ nav: UINavigationController) -> (outlet: UInt32, column: UInt32)? { nil }
  func splitColumnNav(_ outlet: UInt32, _ column: UInt32) -> UINavigationController? { nil }
  func teardownSplitColumns(_ outlet: UInt32) {}
}

final class InteractivePopAnimator: NSObject, UIViewControllerAnimatedTransitioning {
  func transitionDuration(using transitionContext: UIViewControllerContextTransitioning?)
    -> TimeInterval
  { 0.25 }
  func animateTransition(using transitionContext: UIViewControllerContextTransitioning) {
    guard let fromView = transitionContext.view(forKey: .from),
      let toView = transitionContext.view(forKey: .to)
    else {
      transitionContext.completeTransition(!transitionContext.transitionWasCancelled)
      return
    }
    let container = transitionContext.containerView
    container.insertSubview(toView, belowSubview: fromView)
    let width = container.bounds.width
    UIView.animate(
      withDuration: transitionDuration(using: transitionContext),
      animations: { fromView.frame.origin.x = width },
      completion: { _ in
        let completed = !transitionContext.transitionWasCancelled
        if !completed { fromView.frame.origin.x = 0 }
        transitionContext.completeTransition(completed)
      })
  }
}

extension SessionView {
  func navigationController(
    _ navigationController: UINavigationController,
    animationControllerFor operation: UINavigationController.Operation,
    from fromVC: UIViewController,
    to toVC: UIViewController
  ) -> UIViewControllerAnimatedTransitioning? {
    operation == .pop ? interactiveAnimator : nil
  }
  func navigationController(
    _ navigationController: UINavigationController,
    interactionControllerFor animationController: UIViewControllerAnimatedTransitioning
  ) -> UIViewControllerInteractiveTransitioning? {
    interactiveDriver
  }
}

@main
final class ProbeAppDelegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    configurationForConnecting connectingSceneSession: UISceneSession,
    options: UIScene.ConnectionOptions
  ) -> UISceneConfiguration {
    let config = UISceneConfiguration(name: "Exact", sessionRole: connectingSceneSession.role)
    config.delegateClass = SceneDelegate.self
    return config
  }
}

@MainActor
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene, willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    guard let ws = scene as? UIWindowScene else { return }
    let window = UIWindow(windowScene: ws)
    let rootVC = UIViewController()
    let recorder = BoundsRecorder()
    let host = SessionView(frame: window.bounds)
    host.session = Unmanaged.passUnretained(recorder).toOpaque()
    rootVC.view = host
    window.rootViewController = rootVC
    window.makeKeyAndVisible()
    self.window = window

    let onlyCase = CommandLine.arguments.first(where: { $0.hasPrefix("--only=") })?
      .replacingOccurrences(of: "--only=", with: "")
    let shouldRun: (String) -> Bool = { name in onlyCase == nil || onlyCase == name }

    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
      Task { @MainActor in
        await Self.runChecks(window: window, host: host, recorder: recorder, shouldRun: shouldRun)
      }
    }
  }

  static func writeReport(failures: [String]) {
    let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    let out = dir.appendingPathComponent("modal-sheet-bounds.json")
    let data = try! JSONSerialization.data(withJSONObject: ["failures": failures])
    try! data.write(to: out, options: .atomic)
  }

  static func runChecks(
    window: UIWindow, host: SessionView, recorder: BoundsRecorder,
    shouldRun: (String) -> Bool
  ) async {
    var failures: [String] = []
    func check(_ cond: Bool, _ msg: String) {
      if !cond { failures.append(msg) }
    }
    func waitUntil(timeoutMs: UInt64 = 2000, _ predicate: () -> Bool) async -> Bool {
      let deadline = Date(timeIntervalSinceNow: Double(timeoutMs) / 1000.0)
      while !predicate() && Date() < deadline {
        try? await Task.sleep(nanoseconds: 10_000_000)
      }
      return predicate()
    }
    func drainPendingMainTurns() async {
      for _ in 0..<3 {
        await withCheckedContinuation { cont in
          DispatchQueue.main.async { cont.resume() }
        }
      }
    }

    let home = ExactSceneEntry(
      visit: 1, node: 10, outlet: 100, order: 0,
      presentation: ScenePresentation.push.rawValue, route: 1, modal_group: 0, column: 0)
    let sheet = ExactSceneEntry(
      visit: 2, node: 20, outlet: 100, order: 1,
      presentation: ScenePresentation.sheet.rawValue, route: 2, modal_group: 2, column: 0)
    let full = ExactSceneEntry(
      visit: 3, node: 30, outlet: 100, order: 1,
      presentation: ScenePresentation.fullscreen.rawValue, route: 3, modal_group: 3, column: 0)

    if shouldRun("push") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      var secondary = detail
      secondary.column = 1
      check(!SessionView.changesNavigation(from: detail, to: detail), "unchanged visit moved")
      check(SessionView.changesNavigation(from: secondary, to: detail), "missed collapse")
      check(SessionView.changesNavigation(from: detail, to: secondary), "missed expansion")
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      host.snapshot = snap
      snap.all = [100, 10, 40, 50]
      func install(_ stack: [ExactSceneEntry]) {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      }
      install([home])
      let nav = host.navigation[100]!
      check(nav.transitionCoordinator == nil, "initial installation animated")
      host.columns = 2
      install([home, detail])
      check(nav.transitionCoordinator == nil, "split collapse animated an existing detail")
      _ = await waitUntil { nav.transitionCoordinator == nil }
      host.columns = 1
      let previous = nav.topViewController!
      install([home, detail, next])
      let transition = nav.transitionCoordinator
      check(transition?.isAnimated == true && transition?.viewController(forKey: .from) === previous
        && transition?.viewController(forKey: .to) === nav.topViewController,
        "missing native push between retained and new controllers")
      host.navigationController(nav, didShow: previous, animated: true)
      check(host.posts == 0 && host.refused == nil, "late push completion posted Back")
      let finished = await waitUntil { nav.transitionCoordinator == nil }
      check(finished && nav.viewControllers.count == 3, "push failed to settle")
      writeReport(failures: failures)
      return
    }
    if shouldRun("present") {
      // A resize can request attachment before a sheet drag settles.
      let snap = Snapshot()
      var requested = sheet
      requested.presentation = ScenePresentation.inspector.rawValue
      snap.all = [100, 10, 20]
      snap.entries = [home, requested]
      host.snapshot = snap
      host.entryByNode = [10: home, 20: requested]
      let info = UIViewController()
      let moving = DraggingSheet(rootViewController: info)
      host.modals.navigation[2] = moving
      host.modals.order = [2]
      host.modals.outlets[2] = 100
      let pc = UIPresentationController(presentedViewController: moving, presenting: nil)
      host.presentationControllerWillDismiss(pc)
      for item in [requested, sheet] {
        snap.entries = [home, item]
        host.entryByNode[20] = item
        do { try host.presentEntries() } catch { check(false, "drag interrupted") }
        check(host.modals.group(of: moving) == 2 && moving.topViewController === info,
          "a fold during dismissal lost the registered sheet")
      }
      let child = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 2, modal_group: 2)
      snap.all.append(40)
      snap.entries.append(child)
      host.entryByNode[40] = child
      do { try host.presentEntries() } catch { check(false, "push during drag failed") }
      check(moving.topViewController === info, "a push interrupted the drag")
      moving.dragging = false
      host.cancelledSheetDrag(pc)
      await drainPendingMainTurns()
      check(moving.topViewController?.view.tag == 40 && host.posts == 0,
        "a cancelled drag lost a deferred push or posted Back")
      snap.generation += 1
      host.presentationControllerDidDismiss(pc)
      check(host.posts == 0 && host.modals.navigation[2] === moving,
        "a late completion after cancellation removed the surviving sheet")
      moving.dragging = true
      host.presentationControllerWillDismiss(pc)
      snap.generation += 1
      moving.dragging = false
      moving.dismiss(animated: false)
      host.presentationControllerDidDismiss(pc)
      check(host.posts == 0, "a stale dismissal popped replacement content")
      host.modals.retire(keeping: [])
      var guarded = sheet
      guarded.backGuarded = true
      snap.entries = [home, guarded]
      host.modals.navigation[2] = moving
      host.modals.order = [2]
      host.modals.outlets[2] = 100
      check(!host.presentationControllerShouldDismiss(pc) && host.posts == 0,
        "asking permission must not post a guarded Back")
      host.presentationControllerDidAttemptToDismiss(pc)
      check(host.posts == 1 && recorder.backs == 1, "a guarded drag must deliver exactly one Back")

      // A guarded child can arrive after the root has accepted the drag.
      snap.entries = [home, sheet]
      moving.dragging = true
      host.presentationControllerWillDismiss(pc)
      var edited = child
      edited.backGuarded = true
      snap.entries.append(edited)
      host.entryByNode[40] = edited
      do { try host.presentEntries() } catch { check(false, "guarded push during drag failed") }
      moving.dragging = false
      host.presentationControllerDidDismiss(pc)
      host.presentationControllerDidDismiss(pc)
      await drainPendingMainTurns()
      check(host.posts == 2 && recorder.backs == 2,
        "a completed drag bypassed the new guard: \(host.posts) posts and \(recorder.backs) backs")
      let restored = await waitUntil { host.modals.navigation[2]?.topViewController?.view.tag == 40 }
      check(restored, "the guarded child was not restored")
      check(host.modals.navigation[2]?.isModalInPresentation == true, "the new guard was not restored")
      host.modals.retire(keeping: [])
      await drainPendingMainTurns()
    }
"##,
    include_str!("InteractiveNavigation.swift"),
    r##"
    if shouldRun("present") || shouldRun("detent_layout") {
      let snap = Snapshot()
      snap.all = [100, 10, 20]
      snap.entries = [home, sheet]
      host.snapshot = snap
      host.entryByNode = [10: home, 20: sheet]
      do {
        try host.presentEntries()
      } catch {
        check(false, "presentEntries threw: \(error)")
      }
      _ = await waitUntil(timeoutMs: 1200) {
        host.modals.navigation[2]?.viewIfLoaded?.window != nil && !recorder.calls.isEmpty
      }
      await drainPendingMainTurns()

      if let nav = host.modals.navigation[2], let vc = host.controllers[2] {
        check(!recorder.calls.isEmpty, "presenting .pageSheet must report modal container bounds")
        if let lastInitial = recorder.calls.last {
          let expectedInitial = host.entryContent(sheet).size
          check(
            lastInitial.group == 2
              && abs(CGFloat(lastInitial.width) - expectedInitial.width) < 0.5
              && abs(CGFloat(lastInitial.height) - expectedInitial.height) < 0.5,
            "reported sheet bounds \(lastInitial) must match entryContent \(expectedInitial)"
          )
        }
        check(host.takeCount > 0, "changed modal bounds must invoke take()")

        // P1: syncing again at identical bounds produces zero extra calls and schedules no pending sync.
        let countBeforeNoop = recorder.calls.count
        let takesBeforeNoop = host.takeCount
        host.syncModalContainerBounds()
        if let content = vc.view as? SceneContent { host.sceneContentDidLayout(content) }
        check(
          !host.modals.boundsUpdatePending,
          "unchanged SceneContent layout must not schedule an extra async sync"
        )
        check(
          recorder.calls.count == countBeforeNoop && host.takeCount == takesBeforeNoop,
          "unchanged modal bounds must not re-invoke exact_session_set_modal_bounds or take()"
        )

        if shouldRun("detent_layout") {
          let beforeResizeCalls = recorder.calls.count
          let beforeResizeTakes = host.takeCount
          nav.view.frame = CGRect(x: 40, y: 200, width: 320, height: 340)
          vc.view.frame = CGRect(x: 0, y: 0, width: 320, height: 340)
          vc.view.setNeedsLayout()
          vc.view.layoutIfNeeded()
          _ = await waitUntil(timeoutMs: 1000) { recorder.calls.count > beforeResizeCalls }
          await drainPendingMainTurns()

          check(
            recorder.calls.count > beforeResizeCalls,
            "SceneContent.layoutSubviews resize must propagate updated modal bounds"
          )
          if let resized = recorder.calls.last {
            let expectedResized = host.entryContent(sheet).size
            check(
              resized.group == 2
                && abs(CGFloat(resized.width) - expectedResized.width) < 0.5
                && abs(CGFloat(resized.height) - expectedResized.height) < 0.5,
              "resized sheet bounds \(resized) must match new entryContent \(expectedResized)"
            )
          }
          check(host.takeCount > beforeResizeTakes, "resized sheet bounds must invoke take()")
        }

        // Dismiss sheet and verify reportedBounds cleared.
        snap.entries = [home]
        host.entryByNode = [10: home]
        do {
          try host.presentEntries()
        } catch {
          check(false, "dismiss presentEntries threw: \(error)")
        }
        _ = await waitUntil(timeoutMs: 1000) { host.modals.navigation[2] == nil }
        await drainPendingMainTurns()
        check(host.modals.reportedBounds[2] == nil, "retiring modal must clear reportedBounds")
      } else {
        check(false, "expected presented sheet navigation controller")
      }
    }

    if shouldRun("fullscreen") {
      recorder.calls.removeAll()
      let snap = Snapshot()
      snap.all = [100, 10, 30]
      snap.entries = [home, full]
      host.snapshot = snap
      host.entryByNode = [10: home, 30: full]
      do {
        try host.presentEntries()
      } catch {
        check(false, "fullscreen presentEntries threw: \(error)")
      }
      let presented = await waitUntil(timeoutMs: 1500) {
        host.modals.navigation[3]?.viewIfLoaded?.window != nil
      }
      check(presented, ".fullScreen modal must enter window before checking zero bounds reports")
      await drainPendingMainTurns()
      check(
        recorder.calls.isEmpty,
        ".fullScreen modal must not report modal sheet bounds, got \(recorder.calls)"
      )
      snap.entries = [home]
      host.entryByNode = [10: home]
      try? host.presentEntries()
      _ = await waitUntil(timeoutMs: 1000) { host.modals.navigation[3] == nil }
      await drainPendingMainTurns()
    }

    _ = window
    writeReport(failures: failures)
  }
}
"##
);

fn extract_scene_content(app_swift: &str) -> String {
    let start = app_swift
        .find("  final class SceneContent: UIView {")
        .expect("SceneContent in App.swift");
    let rest = &app_swift[start..];
    let end = rest
        .find("\n#endif")
        .expect("closing #endif for SceneContent");
    format!("import UIKit\n{}\n", &rest[..end])
}

fn build_probe_app(
    dir: &Path,
    tag: &str,
    files: &[&Path],
) -> exact_apple_tool::Result<exact_apple_tool::build::Product> {
    let bundle = dir.join(format!("ModalBoundsProbe-{tag}.app"));
    fs::create_dir_all(&bundle).map_err(|e| e.to_string())?;
    let id = format!("org.exact.modal-bounds-probe.{tag}");
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>ModalBoundsProbe</string>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>ModalBoundsProbe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
<key>UILaunchScreen</key><dict/>
<key>UIApplicationSceneManifest</key><dict>
  <key>UIApplicationSupportsMultipleScenes</key><false/>
  <key>UISceneConfigurations</key><dict>
    <key>UIWindowSceneSessionRoleApplication</key><array><dict>
      <key>UISceneConfigurationName</key><string>Exact</string>
      <key>UISceneClassName</key><string>UIWindowScene</string>
      <key>UISceneDelegateClassName</key><string>ModalBoundsProbe.SceneDelegate</string>
    </dict></array>
  </dict>
</dict>
</dict></plist>"#
    );
    fs::write(bundle.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    let executable = bundle.join("ModalBoundsProbe");
    let sdk = exact_apple_tool::sdk_tool(
        "xcrun",
        &exact_apple_tool::strings(&["--sdk", "iphonesimulator", "--show-sdk-path"]),
    )?;
    let triple = if cfg!(target_arch = "aarch64") {
        "arm64-apple-ios17.0-simulator"
    } else {
        "x86_64-apple-ios17.0-simulator"
    };
    let mut args = exact_apple_tool::strings(&[
        "swiftc",
        "-parse-as-library",
        "-sdk",
        &sdk,
        "-target",
        triple,
        "-swift-version",
        "5",
        "-D",
        "NAVIGATION",
        "-module-name",
        "ModalBoundsProbe",
    ]);
    for f in files {
        args.push(f.display().to_string());
    }
    args.extend(["-o".into(), executable.display().to_string()]);
    exact_apple_tool::run_swift(&args, dir)?;
    exact_apple_tool::run(
        "/usr/bin/codesign",
        &exact_apple_tool::strings(&["--force", "--sign", "-", &bundle.display().to_string()]),
    )?;
    Ok(exact_apple_tool::build::Product {
        bundle,
        executable,
        identifier: id,
        executable_bytes: 0,
        bundle_bytes: 0,
        ledger: Default::default(),
    })
}

enum ProbeDevice {
    Pinned(Simulator),
    Ephemeral(String),
}

struct ModalBoundsSim(Option<ProbeDevice>);

impl Drop for ModalBoundsSim {
    fn drop(&mut self) {
        if let Some(ProbeDevice::Ephemeral(udid)) = self.0.take() {
            let _ = Command::new("xcrun")
                .args(["simctl", "shutdown", &udid])
                .output();
            let _ = Command::new("xcrun")
                .args(["simctl", "delete", &udid])
                .output();
        }
    }
}

impl ModalBoundsSim {
    fn acquire(name: &str) -> exact_apple_tool::Result<Self> {
        match Simulator::named(name) {
            Ok(sim) => Ok(Self(Some(ProbeDevice::Pinned(sim)))),
            Err(Failure::Environment(_)) => Self::create_ephemeral(name),
            Err(other) => Err(other),
        }
    }

    fn create_ephemeral(name: &str) -> exact_apple_tool::Result<Self> {
        let out = Command::new("xcrun")
            .args(["simctl", "list", "runtimes", "-j"])
            .output()
            .map_err(|e| format!("list runtimes: {e}"))?;
        let json: serde_json::Value =
            serde_json::from_slice(&out.stdout).map_err(|e| format!("parse runtimes: {e}"))?;
        let mut runtimes: Vec<&serde_json::Value> = json["runtimes"]
            .as_array()
            .ok_or("missing runtimes")?
            .iter()
            .filter(|r| {
                r["isAvailable"].as_bool() == Some(true)
                    && r["identifier"]
                        .as_str()
                        .is_some_and(|id| id.contains(".SimRuntime.iOS-"))
            })
            .collect();
        runtimes.sort_by(|a, b| {
            let id_a = a["identifier"].as_str().unwrap_or("");
            let id_b = b["identifier"].as_str().unwrap_or("");
            id_a.matches('-')
                .count()
                .cmp(&id_b.matches('-').count())
                .then_with(|| id_b.cmp(id_a))
        });
        let runtime = runtimes
            .first()
            .ok_or("no available iOS simulator runtime")?;
        let runtime_id = runtime["identifier"].as_str().ok_or("missing runtime id")?;
        let device_type = runtime["supportedDeviceTypes"]
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .find(|d| {
                        d["identifier"]
                            .as_str()
                            .is_some_and(|id| id.contains("iPhone"))
                    })
                    .and_then(|d| d["identifier"].as_str())
            })
            .ok_or("no iPhone device type for runtime")?;
        let created = Command::new("xcrun")
            .args(["simctl", "create", name, device_type, runtime_id])
            .output()
            .map_err(|e| format!("simctl create: {e}"))?;
        if !created.status.success() {
            return Err(format!(
                "simctl create failed: {}",
                String::from_utf8_lossy(&created.stderr)
            )
            .into());
        }
        let udid = String::from_utf8_lossy(&created.stdout).trim().to_owned();
        let sim = Self(Some(ProbeDevice::Ephemeral(udid.clone())));
        let _ = Command::new("xcrun")
            .args(["simctl", "boot", &udid])
            .status();
        let status = Command::new("xcrun")
            .args(["simctl", "bootstatus", &udid, "-b"])
            .status()
            .map_err(|e| format!("bootstatus: {e}"))?;
        if !status.success() {
            return Err("ephemeral simulator failed to boot".into());
        }
        Ok(sim)
    }

    fn delete(mut self) -> exact_apple_tool::Result<()> {
        match self.0.take() {
            Some(ProbeDevice::Pinned(mut device)) => device.delete(),
            Some(ProbeDevice::Ephemeral(udid)) => {
                let _ = Command::new("xcrun")
                    .args(["simctl", "shutdown", &udid])
                    .output();
                let del = Command::new("xcrun")
                    .args(["simctl", "delete", &udid])
                    .output()
                    .map_err(|e| format!("simctl delete: {e}"))?;
                if !del.status.success() {
                    return Err(format!(
                        "simctl delete failed: {}",
                        String::from_utf8_lossy(&del.stderr)
                    )
                    .into());
                }
                Ok(())
            }
            None => Ok(()),
        }
    }
}

fn run_probe(
    device: &mut ModalBoundsSim,
    product: &exact_apple_tool::build::Product,
    args: &[&str],
) -> exact_apple_tool::Result<Vec<String>> {
    let record = "modal-sheet-bounds.json";
    match device.0.as_mut().expect("simulator active") {
        ProbeDevice::Pinned(sim) => {
            sim.install(product)?;
            let _ = fs::remove_file(sim.documents(product)?.join(record));
            let pid = sim.start(product, args)?;
            let out = sim.tree(product, record, pid);
            sim.stop(pid)?;
            let failures = out?["failures"]
                .as_array()
                .ok_or("missing failures array")?
                .iter()
                .map(|v| v.as_str().unwrap_or_default().to_owned())
                .collect();
            Ok(failures)
        }
        ProbeDevice::Ephemeral(udid) => {
            let inst = Command::new("xcrun")
                .args([
                    "simctl",
                    "install",
                    udid,
                    &product.bundle.display().to_string(),
                ])
                .output()
                .map_err(|e| format!("simctl install: {e}"))?;
            if !inst.status.success() {
                return Err(format!(
                    "simctl install failed: {}",
                    String::from_utf8_lossy(&inst.stderr)
                )
                .into());
            }
            let data_out = Command::new("xcrun")
                .args([
                    "simctl",
                    "get_app_container",
                    udid,
                    &product.identifier,
                    "data",
                ])
                .output()
                .map_err(|e| format!("get_app_container: {e}"))?;
            let docs =
                PathBuf::from(String::from_utf8_lossy(&data_out.stdout).trim()).join("Documents");
            let report_path = docs.join(record);
            let _ = fs::remove_file(&report_path);
            let stderr_path = docs.join(format!("{record}.stderr"));
            let _ = fs::remove_file(&stderr_path);
            let mut launch = Command::new("xcrun");
            launch.args([
                "simctl",
                "launch",
                &format!("--stderr={}", stderr_path.display()),
                udid,
                &product.identifier,
            ]);
            launch.args(args);
            let launched = launch.output().map_err(|e| format!("simctl launch: {e}"))?;
            if !launched.status.success() {
                return Err(format!(
                    "simctl launch failed: {}",
                    String::from_utf8_lossy(&launched.stderr)
                )
                .into());
            }
            let deadline = Instant::now() + Duration::from_secs(30);
            let content = loop {
                if let Ok(bytes) = fs::read(&report_path) {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                        break Ok(val);
                    }
                }
                if Instant::now() >= deadline {
                    let log = fs::read_to_string(&stderr_path).unwrap_or_default();
                    break Err(Failure::Internal(format!(
                        "timed out waiting for {record} in {} (stderr: {log})",
                        docs.display()
                    )));
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let _ = Command::new("xcrun")
                .args(["simctl", "terminate", udid, &product.identifier])
                .output();
            let failures = content?["failures"]
                .as_array()
                .ok_or("missing failures array")?
                .iter()
                .map(|v| v.as_str().unwrap_or_default().to_owned())
                .collect();
            Ok(failures)
        }
    }
}

#[test]
#[ignore = "creates and deletes its own simulator; verifies modal .pageSheet bounds sync and W1 seeds"]
fn modal_page_sheet_reports_container_bounds_across_presentation_and_detent_resize(
) -> exact_apple_tool::Result<()> {
    let swift_dir = repo_root().join("apple/swift");
    let nav_src = fs::read_to_string(swift_dir.join("Navigation.swift")).unwrap();
    let modal_src = fs::read_to_string(swift_dir.join("ModalPresent.swift")).unwrap();
    let app_src = fs::read_to_string(swift_dir.join("App.swift")).unwrap();
    let scene_content_src = extract_scene_content(&app_src);

    let tmp = tempfile::tempdir().unwrap();
    let nav_path = tmp.path().join("Navigation.swift");
    let modal_path = tmp.path().join("ModalPresent.swift");
    let content_path = tmp.path().join("SceneContent.swift");
    let harness_path = tmp.path().join("Harness.swift");

    fs::write(&nav_path, &nav_src).unwrap();
    fs::write(&modal_path, &modal_src).unwrap();
    fs::write(&content_path, &scene_content_src).unwrap();
    fs::write(&harness_path, MODAL_BOUNDS_HARNESS).unwrap();

    let control = build_probe_app(
        tmp.path(),
        "control",
        &[&nav_path, &modal_path, &content_path, &harness_path],
    )?;

    // W1 seed 1: disabling `scheduleModalBoundsSync()` body MUST fail presentation bounds check.
    let present_seed_src = nav_src.replacen(
        "  func scheduleModalBoundsSync() {\n",
        "  func scheduleModalBoundsSync() {\n    return\n",
        1,
    );
    assert_ne!(present_seed_src, nav_src);
    let present_seed_path = tmp.path().join("NavigationSeed.swift");
    fs::write(&present_seed_path, &present_seed_src).unwrap();
    let present_seed = build_probe_app(
        tmp.path(),
        "present-seed",
        &[
            &present_seed_path,
            &modal_path,
            &content_path,
            &harness_path,
        ],
    )?;

    // W1 seed 2: disabling `sceneContentDidLayoutHook(host, self)` in `SceneContent.layoutSubviews`
    // MUST fail live detent/container resize check.
    let layout_seed_src = scene_content_src.replace("sceneContentDidLayoutHook(host, self)", "()");
    assert_ne!(layout_seed_src, scene_content_src);
    let layout_seed_path = tmp.path().join("SceneContentSeed.swift");
    fs::write(&layout_seed_path, &layout_seed_src).unwrap();
    let layout_seed = build_probe_app(
        tmp.path(),
        "layout-seed",
        &[&nav_path, &modal_path, &layout_seed_path, &harness_path],
    )?;

    // Exercise the original unanimated installation without modifying the shipping host.
    let push_seed_src = nav_src.replace(
        "nav.pushViewController(destination, animated: true)",
        "nav.pushViewController(destination, animated: false)",
    );
    assert_ne!(push_seed_src, nav_src);
    let push_path = tmp.path().join("PushSeed.swift");
    fs::write(&push_path, push_seed_src).unwrap();
    let push_seed = build_probe_app(
        tmp.path(),
        "push-seed",
        &[&push_path, &modal_path, &content_path, &harness_path],
    )?;

    // W1 seed: forcing unanimated pop MUST fail main and modal pop animation checks.
    let pop_seed_src = nav_src.replace(
        "nav.popViewController(animated: !UIAccessibility.isReduceMotionEnabled)",
        "nav.popViewController(animated: false)",
    );
    assert_ne!(pop_seed_src, nav_src);
    let pop_path = tmp.path().join("PopSeed.swift");
    fs::write(&pop_path, pop_seed_src).unwrap();
    let pop_seed = build_probe_app(
        tmp.path(),
        "pop-seed",
        &[&pop_path, &modal_path, &content_path, &harness_path],
    )?;

    // W1 seed: disabling interactivePopGestureRecognizer MUST fail the swipe-back check.
    let swipe_seed_src = nav_src.replacen(
        "        navigation[outlet] = nav\n      }\n",
        "        navigation[outlet] = nav\n        nav.interactivePopGestureRecognizer?.isEnabled = false\n      }\n",
        1,
    );
    assert_ne!(swipe_seed_src, nav_src);
    let swipe_path = tmp.path().join("SwipeSeed.swift");
    fs::write(&swipe_path, swipe_seed_src).unwrap();
    let swipe_seed = build_probe_app(
        tmp.path(),
        "swipe-seed",
        &[&swipe_path, &modal_path, &content_path, &harness_path],
    )?;

    // W1 seed: disabling interactive swipe deferral MUST fail mid-drag overwrite check.
    let interactive_seed_src = nav_src.replacen(
        "if let coordinator = nav.transitionCoordinator, isInteractiveTransition(coordinator) {",
        "if false, let coordinator = nav.transitionCoordinator, isInteractiveTransition(coordinator) {",
        1,
    );
    assert_ne!(interactive_seed_src, nav_src);
    let interactive_path = tmp.path().join("InteractiveSeed.swift");
    fs::write(&interactive_path, interactive_seed_src).unwrap();
    let interactive_seed = build_probe_app(
        tmp.path(),
        "interactive-seed",
        &[&interactive_path, &modal_path, &content_path, &harness_path],
    )?;

    // W1 seed: reverting isInteractiveTransition to coordinator.isInteractive MUST fail post-lift checks.
    let post_lift_seed_src = nav_src.replacen(
        "return coordinator.isInteractive || coordinator.initiallyInteractive",
        "return coordinator.isInteractive",
        1,
    );
    assert_ne!(post_lift_seed_src, nav_src);
    let post_lift_path = tmp.path().join("PostLiftSeed.swift");
    fs::write(&post_lift_path, post_lift_seed_src).unwrap();
    let post_lift_seed = build_probe_app(
        tmp.path(),
        "post-lift-seed",
        &[&post_lift_path, &modal_path, &content_path, &harness_path],
    )?;

    let mut device =
        ModalBoundsSim::acquire(&format!("modal-sheet-bounds-{}", std::process::id()))?;
    let outcome = (|| -> exact_apple_tool::Result<()> {
        let push = run_probe(&mut device, &control, &["--only=push"])?;
        assert!(push.is_empty(), "push failures: {push:?}");
        let missing = run_probe(&mut device, &push_seed, &["--only=push"])?;
        assert!(
            missing.iter().any(|f| f.contains("missing native push")),
            "{missing:?}"
        );
        let interactive = run_probe(&mut device, &control, &["--only=interactive"])?;
        assert!(
            interactive.is_empty(),
            "interactive failures: {interactive:?}"
        );
        let overwritten_interactive =
            run_probe(&mut device, &interactive_seed, &["--only=interactive"])?;
        assert!(
            overwritten_interactive
                .iter()
                .any(|f| f.contains("interactive swipe-back overwritten mid-drag")),
            "W1 interactive seed must fail mid-drag overwrite check, got: {overwritten_interactive:?}"
        );
        let broken_post_lift = run_probe(&mut device, &post_lift_seed, &["--only=interactive"])?;
        assert!(
            broken_post_lift.iter().any(|f| f.contains("post-lift")),
            "W1 post-lift seed must fail post-lift checks, got: {broken_post_lift:?}"
        );
        let pop = run_probe(&mut device, &control, &["--only=pop"])?;
        assert!(pop.is_empty(), "pop failures: {pop:?}");
        let missing_modal_push = run_probe(&mut device, &push_seed, &["--only=pop"])?;
        assert!(
            missing_modal_push
                .iter()
                .any(|f| f.contains("missing modal native push")),
            "W1 push seed must fail modal push check, got: {missing_modal_push:?}"
        );
        let missing_pop = run_probe(&mut device, &pop_seed, &["--only=pop"])?;
        assert!(
            missing_pop.iter().any(|f| f.contains("missing native pop"))
                && missing_pop
                    .iter()
                    .any(|f| f.contains("missing modal native pop")),
            "W1 pop seed must fail main and modal pop checks, got: {missing_pop:?}"
        );
        let disabled_swipe = run_probe(&mut device, &swipe_seed, &["--only=pop"])?;
        assert!(
            disabled_swipe
                .iter()
                .any(|f| f.contains("interactivePopGestureRecognizer disabled")),
            "W1 swipe seed must fail interactivePopGestureRecognizer check, got: {disabled_swipe:?}"
        );
        let failures = run_probe(&mut device, &control, &[])?;
        assert!(
            failures.is_empty(),
            "control modal sheet bounds probe failed: {failures:?}"
        );

        let present_failures = run_probe(&mut device, &present_seed, &["--only=present"])?;
        assert!(
            present_failures
                .iter()
                .any(|f| f.contains("presenting .pageSheet must report modal container bounds")),
            "W1 present seed must fail presentation bounds check, got: {present_failures:?}"
        );

        let layout_failures = run_probe(&mut device, &layout_seed, &["--only=detent_layout"])?;
        assert!(
            layout_failures.iter().any(|f| {
                f.contains("SceneContent.layoutSubviews resize must propagate updated modal bounds")
            }),
            "W1 layout seed must fail detent/container resize check, got: {layout_failures:?}"
        );
        Ok(())
    })();
    let deleted = device.delete();
    outcome?;
    deleted
}
