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

const MODAL_BOUNDS_HARNESS: &str = r##"
import Foundation
import UIKit

enum ScenePresentation: UInt32 { case push = 0, sheet = 1, fullscreen = 2 }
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
  var backGuarded: Bool { false }
  var stackOrder: UInt32 { order }
}

final class Snapshot {
  var header = ExactSceneHeader()
  var all: [UInt32] = []
  var entries: [ExactSceneEntry] = []
  func place(_ id: UInt32) -> Int? { all.firstIndex(of: id) }
}

final class BoundsRecorder {
  var calls: [(group: UInt32, width: Float, height: Float)] = []
  var returnStatus: Int32 = 1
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
func exact_session_back(_ raw: UnsafeMutableRawPointer?) -> Bool { true }

@MainActor @inline(__always)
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
    if shouldRun("interactive") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      host.snapshot = snap
      snap.all = [100, 10, 20, 40, 50]
      func syncInstall(_ stack: [ExactSceneEntry]) {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: false) }
      }
      func startInteractivePop(_ nav: UINavigationController, progress: CGFloat) async {
        let animator = InteractivePopAnimator()
        let driver = UIPercentDrivenInteractiveTransition()
        host.interactiveAnimator = animator
        host.interactiveDriver = driver
        nav.popViewController(animated: true)
        _ = await waitUntil(timeoutMs: 500) { nav.transitionCoordinator?.isInteractive == true }
        driver.update(progress)
      }

      syncInstall([home, detail])
      let nav = host.navigation[100]!
      let homeVC = host.controllers[home.visit]!
      let detailVC = host.controllers[detail.visit]!

      // 1. Unchanged stack with repeated concurrent revisions during drag, then CANCEL -> 0 Backs.
      await startInteractivePop(nav, progress: 0.35)
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive pop did not enter interactive state before cancel check"
      )
      for _ in 0..<3 {
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1
          && Set(host.interactiveReconcileOutlets.keys) == [100],
        "interactive swipe-back overwritten mid-drag (cancel case)"
      )
      let cancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      cancelDriver?.cancel()
      let cancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        cancelSettled && nav.viewControllers == [homeVC, detailVC] && host.posts == 0
          && host.refused == nil,
        "cancelled interactive swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 2. Unchanged stack with concurrent revision during drag, then FINISH -> 1 Back, no snap-back.
      await startInteractivePop(nav, progress: 0.65)
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (finish case)"
      )
      let finishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      finishDriver?.finish()
      let finishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        finishSettled && nav.viewControllers == [homeVC] && host.posts == 1
          && host.refused == nil,
        "completed interactive swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 3. Divergent push during drag, then CANCEL -> reconciles to [home, detail, next], 0 Backs.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.3)
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (divergent cancel case)"
      )
      let divCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      divCancelDriver?.cancel()
      let divCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        divCancelSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "divergent cancelled swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 4. Divergent push during drag, then FINISH -> reconciles to [home, detail, next], 0 Backs, no refuse.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.7)
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (divergent finish case)"
      )
      let divFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      divFinishDriver?.finish()
      let divFinishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        divFinishSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "divergent finished swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 5. Modal sheet presented during interactive swipe -> FINISH -> 0 Backs, sheet intact, main reconciles.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.7)
      snap.entries = [home, detail, sheet]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      let sheetPresentedMidSwipe = await waitUntil(timeoutMs: 1200) {
        host.modals.navigation[2]?.presentingViewController != nil
      }
      check(
        sheetPresentedMidSwipe && nav.transitionCoordinator?.isInteractive == true
          && nav.viewControllers.count == 1,
        "modal sheet mid-swipe setup failed (presented=\(sheetPresentedMidSwipe), interactive=\(nav.transitionCoordinator?.isInteractive == true))"
      )
      let modalFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      modalFinishDriver?.finish()
      let modalFinishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        modalFinishSettled && host.posts == 0 && host.refused == nil
          && nav.viewControllers == [homeVC, detailVC]
          && host.modals.navigation[2]?.presentingViewController != nil
          && host.modals.navigation[2]?.viewIfLoaded?.window != nil
          && host.interactiveDivergedNavs.isEmpty,
        "modal presented during interactive swipe failed (posts=\(host.posts), mainCount=\(nav.viewControllers.count), modalUp=\(host.modals.navigation[2]?.presentingViewController != nil), refused=\(host.refused ?? "nil"))"
      )
      syncInstall([home, detail])
      _ = await waitUntil(timeoutMs: 1000) { host.modals.navigation[2] == nil }
      await drainPendingMainTurns()

      // 6. Concurrent route removal at mid-swipe retains .from content through transition completion/cancellation.
      host.posts = 0
      syncInstall([home, detail])
      let draggedDetailVC = host.controllers[detail.visit]!
      let draggedChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      draggedDetailVC.view.addSubview(draggedChild)
      await startInteractivePop(nav, progress: 0.45)
      check(
        nav.transitionCoordinator?.isInteractive == true
          && nav.transitionCoordinator?.viewController(forKey: .from) === draggedDetailVC,
        "interactive .from setup failed before concurrent removal check"
      )
      snap.entries = [home]
      host.entryByNode = [10: home]
      host.retainDepartingLayers([detail.visit], replacing: [], with: snap, animated: true)
      let retainedFromMidSwipe = host.retireNavigationView(draggedChild)
      host.departingLayers.removeAll()
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        retainedFromMidSwipe && draggedChild.superview === draggedDetailVC.view
          && nav.transitionCoordinator?.isInteractive == true,
        "concurrent removal mid-swipe dropped .from departing view (retained=\(retainedFromMidSwipe))"
      )
      let removeCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      removeCancelDriver?.cancel()
      let removeCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        removeCancelSettled && nav.viewControllers == [homeVC] && host.posts == 0
          && host.refused == nil,
        "concurrent removal mid-swipe failed to reconcile after cancel (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 7. Chrome-only (!navChanged) navigation bar visibility update deferred during interactive swipe applies on cancel.
      host.posts = 0
      syncInstall([home, detail])
      nav.setNavigationBarHidden(false, animated: false)
      await startInteractivePop(nav, progress: 0.35)
      let deferredInteractiveBar = deferPendingNavigationBarHidden(host, outlet: 100, hidden: true)
      host.finishPendingPops()
      check(
        deferredInteractiveBar && !nav.isNavigationBarHidden && host.pendingBarHidden[100] == true
          && host.interactiveChromeCoords.count == 1,
        "chrome-only interactive bar deferral failed mid-swipe"
      )
      let chromeCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      chromeCancelDriver?.cancel()
      let chromeCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveChromeCoords.isEmpty
      }
      await drainPendingMainTurns()
      check(
        chromeCancelSettled && nav.isNavigationBarHidden && host.pendingBarHidden.isEmpty
          && host.posts == 0 && host.refused == nil,
        "chrome-only deferred bar visibility dropped on cancelled swipe (hidden=\(nav.isNavigationBarHidden), pending=\(host.pendingBarHidden.count))"
      )
      nav.setNavigationBarHidden(false, animated: false)

      // 8. Post-lift interactive swipe (isInteractive == false && initiallyInteractive == true):
      func startPostLiftPop(_ nav: UINavigationController) async -> Bool {
        await startInteractivePop(nav, progress: 0.2)
        let d = host.interactiveDriver
        host.interactiveDriver = nil
        host.interactiveAnimator = nil
        d?.finish()
        try? await Task.sleep(nanoseconds: 25_000_000)
        return nav.transitionCoordinator?.isInteractive == false
          && nav.transitionCoordinator?.initiallyInteractive == true
      }

      // 8a. Divergent push [home, detail, next] post-lift -> reconciles cleanly, 0 Backs, no refuse.
      host.posts = 0
      syncInstall([home, detail])
      let postLiftPushReady = await startPostLiftPop(nav)
      check(postLiftPushReady, "post-lift push did not reach non-interactive initiallyInteractive state")
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.viewControllers.count == 1 && Set(host.interactiveReconcileOutlets.keys) == [100],
        "post-lift push overwrote in-flight interactive pop"
      )
      let postLiftPushSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftPushSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "post-lift push failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 8b. Unchanged stack post-lift -> posts 1 Back, no snap-back restore.
      host.posts = 0
      syncInstall([home, detail])
      let postLiftSameReady = await startPostLiftPop(nav)
      check(postLiftSameReady, "post-lift unchanged did not reach non-interactive initiallyInteractive state")
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.viewControllers.count == 1 && Set(host.interactiveReconcileOutlets.keys) == [100],
        "post-lift unchanged revision restored detail mid-flight"
      )
      let postLiftSameSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftSameSettled && nav.viewControllers == [homeVC] && host.posts == 1
          && host.refused == nil,
        "post-lift unchanged failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 8c. Concurrent detail removal post-lift -> retains .from view and settles on [home].
      host.posts = 0
      syncInstall([home, detail])
      let postLiftDetailVC = host.controllers[detail.visit]!
      let postLiftChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      postLiftDetailVC.view.addSubview(postLiftChild)
      let postLiftRemReady = await startPostLiftPop(nav)
      check(postLiftRemReady, "post-lift removal did not reach non-interactive initiallyInteractive state")
      snap.entries = [home]
      host.entryByNode = [10: home]
      host.retainDepartingLayers([detail.visit], replacing: [], with: snap, animated: true)
      let retainedPostLift = host.retireNavigationView(postLiftChild)
      host.departingLayers.removeAll()
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        retainedPostLift && postLiftChild.superview === postLiftDetailVC.view,
        "post-lift concurrent removal dropped .from departing view (retained=\(retainedPostLift))"
      )
      let postLiftRemSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftRemSettled && nav.viewControllers == [homeVC] && host.posts == 0
          && host.refused == nil,
        "post-lift removal failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 9. Split-column column-0 interactive swipe ignores column-1 entries when checking divergence.
      host.posts = 0
      let col1 = ExactSceneEntry(visit: 9, node: 90, outlet: 100, order: 2, column: 1)
      syncInstall([home, detail])
      host.columns = 2
      snap.entries = [home, detail, col1]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      await startInteractivePop(nav, progress: 0.6)
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        host.interactiveDivergedNavs.isEmpty,
        "split column-0 swipe falsely diverged on column-1 entries"
      )
      let splitFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      splitFinishDriver?.finish()
      let splitSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        splitSettled && nav.viewControllers == [homeVC] && host.posts == 1 && host.refused == nil,
        "split column-0 swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )
      host.columns = 1

      writeReport(failures: failures)
      return
    }
    if shouldRun("pop") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      let other = ExactSceneEntry(visit: 6, node: 60, outlet: 100, order: 2)
      let extra = ExactSceneEntry(visit: 7, node: 70, outlet: 100, order: 3)
      let sheetDetail = ExactSceneEntry(
        visit: 8, node: 80, outlet: 100, order: 2,
        presentation: ScenePresentation.sheet.rawValue, route: 4, modal_group: 2, column: 0)
      host.snapshot = snap
      snap.all = [100, 10, 20, 40, 50, 60, 70, 80]
      func applyStack(
        _ stack: [ExactSceneEntry], removed: Set<UInt64> = [], replacing old: [ExactSceneEntry] = [],
        animate: Bool = true, retireCheck: (() -> Void)? = nil, beforeFinish: (() -> Void)? = nil
      ) {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        host.retainDepartingLayers(
          removed, replacing: old, with: snap,
          animated: animate && !UIAccessibility.isReduceMotionEnabled)
        retireCheck?()
        if animate {
          UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
          beforeFinish?()
          host.departingLayers.removeAll()
          host.finishPendingPops()
        } else {
          UIView.performWithoutAnimation {
            try! host.presentEntries(animatePush: false)
            beforeFinish?()
            host.departingLayers.removeAll()
            host.finishPendingPops()
          }
        }
      }

      // Initial install stays synchronous and keeps interactivePopGestureRecognizer enabled.
      applyStack([home])
      let nav = host.navigation[100]!
      check(nav.transitionCoordinator == nil, "initial installation animated")
      check(
        nav.interactivePopGestureRecognizer?.isEnabled == true,
        "interactivePopGestureRecognizer disabled on non-guarded UINavigationController"
      )

      // Multi-route install stays synchronous; replacement stays synchronous and does not retain layers.
      applyStack([home, detail, next])
      check(nav.transitionCoordinator == nil && nav.viewControllers.count == 3, "multi-route install animated")
      var replacementRetained = true
      applyStack([home, detail, other], removed: [next.visit]) {
        replacementRetained = !host.departingLayers.isEmpty
      }
      check(!replacementRetained, "replacement retained departingLayers unexpectedly")
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[other.visit],
        "replacement animated unexpectedly"
      )

      // performWithoutAnimation (animatePush: false) pop stays synchronous and does not retain layers.
      applyStack([home, detail, other, extra], animate: false)
      check(nav.transitionCoordinator == nil && nav.viewControllers.count == 4, "suppressed push animated")
      var suppressedRetained = true
      applyStack([home, detail, other], removed: [extra.visit], animate: false) {
        suppressedRetained = !host.departingLayers.isEmpty
      }
      check(!suppressedRetained, "performWithoutAnimation pop retained departingLayers unexpectedly")
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 3,
        "performWithoutAnimation pop animated unexpectedly"
      )

      // Multi-route pop stays synchronous and does not retain layers.
      applyStack([home, detail, other, extra], animate: false)
      var multiPopRetained = true
      applyStack([home, detail], removed: [other.visit, extra.visit]) {
        multiPopRetained = !host.departingLayers.isEmpty
      }
      check(!multiPopRetained, "multi-route pop retained departingLayers unexpectedly")
      check(nav.transitionCoordinator == nil && nav.viewControllers.count == 2, "multi-route pop animated")
      applyStack([home, detail, other], animate: false)

      // Visible single-route unguarded pop retains departing hierarchy, defers nav bar hide, animates, and settles.
      nav.setNavigationBarHidden(false, animated: false)
      let popped = host.controllers[other.visit]!
      let destination = host.controllers[detail.visit]!
      let departingChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      popped.view.addSubview(departingChild)
      var retainedDuringRemove = false
      var deferredBar = false
      var barVisibleBeforePop = false
      applyStack([home, detail], removed: [other.visit], retireCheck: {
        retainedDuringRemove = host.retireNavigationView(departingChild)
      }, beforeFinish: {
        deferredBar = deferPendingNavigationBarHidden(host, outlet: 100, hidden: true)
        barVisibleBeforePop = !nav.isNavigationBarHidden
      })
      check(retainedDuringRemove && departingChild.superview === popped.view, "departing view was not retained during pop")
      check(deferredBar && barVisibleBeforePop && nav.isNavigationBarHidden && host.pendingBarHidden.isEmpty,
        "pending pop bar-hidden state snapped early or did not apply")
      let popTransition = nav.transitionCoordinator
      check(
        popTransition?.isAnimated == true
          && popTransition?.viewController(forKey: .from) === popped
          && popTransition?.viewController(forKey: .to) === destination,
        "missing native pop between outgoing and destination controllers"
      )
      let popSettled = await waitUntil { nav.transitionCoordinator == nil }
      nav.setNavigationBarHidden(false, animated: false)
      check(
        popSettled && nav.viewControllers.count == 2 && nav.topViewController === destination
          && host.posts == 0 && host.refused == nil,
        "pop failed to settle cleanly"
      )

      // UIKit-driven pop (swipe-back / native Back) fires didShow -> postBack cleanly, and
      // the following revision does not animate a second pop.
      nav.popViewController(animated: true)
      _ = await waitUntil { nav.transitionCoordinator == nil && host.posts == 1 }
      check(
        host.posts == 1 && host.refused == nil,
        "UIKit-driven pop failed to postBack cleanly (posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )
      applyStack([home], removed: [detail.visit])
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 1,
        "revision after UIKit-driven pop started a duplicate transition"
      )

      // Already-presented modal UINavigationController animates visible single-route push and pop.
      applyStack([home, sheet])
      let modalReady = await waitUntil(timeoutMs: 1500) {
        guard let m = host.modals.navigation[2] else { return false }
        return m.viewIfLoaded?.window != nil && m.transitionCoordinator == nil && !m.isBeingPresented
      }
      check(modalReady, "modal sheet failed to present")
      if let modalNav = host.modals.navigation[2], let sheetVC = host.controllers[sheet.visit] {
        check(
          modalNav.interactivePopGestureRecognizer?.isEnabled == true,
          "interactivePopGestureRecognizer disabled on modal UINavigationController"
        )
        let cover = UIViewController()
        modalNav.present(cover, animated: false)
        let coverUp = await waitUntil(timeoutMs: 1000) {
          modalNav.presentedViewController === cover && modalNav.transitionCoordinator == nil
            && !cover.isBeingPresented
        }
        check(coverUp, "cover controller failed to present over modalNav")
        applyStack([home, sheet, sheetDetail])
        check(
          modalNav.transitionCoordinator == nil && modalNav.viewControllers.count == 2,
          "covered modal animated push behind presented controller (coord=\(modalNav.transitionCoordinator != nil), count=\(modalNav.viewControllers.count))"
        )
        var coveredModalRetained = true
        applyStack([home, sheet], removed: [sheetDetail.visit]) {
          coveredModalRetained = !host.departingLayers.isEmpty
        }
        check(
          !coveredModalRetained && modalNav.transitionCoordinator == nil
            && modalNav.viewControllers.count == 1,
          "covered modal animated pop or retained layers behind presented controller (retained=\(coveredModalRetained), coord=\(modalNav.transitionCoordinator != nil), count=\(modalNav.viewControllers.count))"
        )
        modalNav.dismiss(animated: false)
        _ = await waitUntil(timeoutMs: 1000) {
          modalNav.presentedViewController == nil && modalNav.transitionCoordinator == nil
        }

        applyStack([home, sheet, sheetDetail])
        let modalPush = modalNav.transitionCoordinator
        check(
          modalPush?.isAnimated == true
            && modalPush?.viewController(forKey: .from) === sheetVC
            && modalPush?.viewController(forKey: .to) === modalNav.topViewController,
          "missing modal native push between root and detail controllers"
        )
        let modalPushSettled = await waitUntil { modalNav.transitionCoordinator == nil }
        check(modalPushSettled && modalNav.viewControllers.count == 2, "modal push failed to settle")

        modalNav.setNavigationBarHidden(false, animated: false)
        let modalPopped = host.controllers[sheetDetail.visit]!
        var deferredModalBar = false
        var modalBarVisibleBeforePop = false
        applyStack([home, sheet], removed: [sheetDetail.visit], beforeFinish: {
          deferredModalBar = deferPendingModalBarHidden(host, group: 2, hidden: true)
          modalBarVisibleBeforePop = !modalNav.isNavigationBarHidden
        })
        check(
          deferredModalBar && modalBarVisibleBeforePop && modalNav.isNavigationBarHidden
            && host.pendingModalBarHidden.isEmpty,
          "pending modal pop bar-hidden state snapped early or did not apply"
        )
        let modalPop = modalNav.transitionCoordinator
        check(
          modalPop?.isAnimated == true
            && modalPop?.viewController(forKey: .from) === modalPopped
            && modalPop?.viewController(forKey: .to) === sheetVC,
          "missing modal native pop between outgoing and destination controllers"
        )
        let modalPopSettled = await waitUntil { modalNav.transitionCoordinator == nil }
        check(
          modalPopSettled && modalNav.viewControllers.count == 1 && host.refused == nil,
          "modal pop failed to settle"
        )

        applyStack([home], removed: [sheet.visit])
        _ = await waitUntil(timeoutMs: 1000) { host.modals.navigation[2] == nil }
      }
      writeReport(failures: failures)
      return
    }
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
"##;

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
