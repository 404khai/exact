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
