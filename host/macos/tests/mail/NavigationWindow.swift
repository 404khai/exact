extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView else { fatalError("missing window") }
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func until(_ label: String, _ ready: () -> Bool) {
      let deadline = Date().addingTimeInterval(10)
      while true {
        window.layoutIfNeeded()
        if ready() { return }
        if Date() > deadline {
          let entries =
            host.snapshot?.entries.map { "\($0.node):\(host.testIds[$0.node] ?? "-")" } ?? []
          fatalError(
            "waiting for \(label), entries \(entries), nodes \(host.testIds.values.sorted())")
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    until("inbox") { find("open-0") != nil }
    guard let session = host.session, let rows = find("rows"),
      let list = host.views[rows] as? SceneScrollView
    else { fatalError("inbox missing list") }
    guard macCoreOffMain == expectsWorker else { fatalError("wrong session owner") }
    func clearance(_ rev: UInt64, _ id: UInt32) -> ExactScrollClearance? {
      var value = ExactScrollClearance()
      return exact_session_scroll_clearance(session, rev, id, &value) ? value : nil
    }
    let first = host.snapshot!.header.revision
    guard clearance(first, rows) != nil else { fatalError("missing primary list clearance") }
    guard host.performAccessiblePress(find("cover")!) else { fatalError("cover refused") }
    until("window cover") { window.styleMask.contains(.fullSizeContentView) }
    guard clearance(first, rows) == nil else { fatalError("stale clearance") }
    guard scriptAppScroll(host, rows, 1200), scriptAppScrollSettle(host, rows) else {
      fatalError("scroll refused")
    }
    until("message row") { find("open-30") != nil }
    for visit in 0..<2 {
      guard host.performAccessiblePress(find("open-30")!) else { fatalError("link refused") }
      until("conversation") {
        guard let body = find("body") else { return false }
        return host.snapshot?.text(body) == "Message body" && list.isHiddenOrHasHiddenAncestor
      }
      let size = host.bounds.size
      let detail = find("contents")!
      let safe = ExactSafeAreaInsets(top: 32, right: 0, bottom: 0, left: 0)
      guard
        exact_session_resize_with_insets(
          session, Float(size.width), Float(size.height),
          Float(NSFont.systemFontSize), safe) >= 0
      else { fatalError("resize refused") }
      host.take()
      until("toolbar clearance") {
        guard let measured = clearance(host.snapshot!.header.revision, detail) else { return false }
        return measured.credit.top == 32 && measured.padding.top == 32
      }
      guard let pane = host.views[detail] as? SceneScrollView,
        !pane.automaticallyAdjustsContentInsets
      else { fatalError("missing padding") }
      pane.contentView.scroll(to: NSPoint(x: 0, y: 120))
      pane.reflectScrolledClipView(pane.contentView)
      window.layoutIfNeeded()
      let position = pane.flippedDoc.convert(NSPoint.zero, to: nil).y
      guard abs(pane.contentView.bounds.minY - 120) <= 0.5 else {
        fatalError("detail did not scroll")
      }
      let rev = host.snapshot!.header.revision
      for fixed in [true, false] {
        guard host.performAccessiblePress(find("toggle")!) else { fatalError("toggle refused") }
        until("change padding source") {
          pane.automaticallyAdjustsContentInsets == fixed
        }
        guard host.snapshot!.header.revision == rev, host.views[detail] === pane,
          let reading = clearance(rev, detail), reading.padding.top == 32,
          reading.credit.top == (fixed ? 0 : 32),
          abs(pane.flippedDoc.convert(NSPoint.zero, to: nil).y - position) <= 0.5
        else { fatalError("padding change replaced the scene, scroll view or row position") }
      }
      if visit == 1 {
        guard host.performAccessiblePress(find("hold")!) else { fatalError("minimum refused") }
        until("minimum padding") {
          clearance(host.snapshot!.header.revision, detail)?.padding.top == 140
        }
        let fixedRev = host.snapshot!.header.revision
        let original = host.additionalSafeAreaInsets
        let initial = host.safeAreaInsets.top
        let anchor = pane.flippedDoc.convert(NSPoint.zero, to: nil).y
        for depth: CGFloat in [16, 32, 0] {
          var extra = original
          extra.top += depth
          host.additionalSafeAreaInsets = extra
          until("window clearance at +\(depth)") {
            guard let measured = clearance(fixedRev, detail) else { return false }
            return host.safeAreaInsets.top == initial + depth
              && pane.safeAreaInsets.top == host.safeAreaInsets.top
              && measured.credit.top == Float(host.safeAreaInsets.top)
              && pane.scrollerInsets.top == pane.safeAreaInsets.top && pane.contentInsets.top == 0
          }
          let y = pane.flippedDoc.convert(NSPoint.zero, to: nil).y
          guard host.snapshot!.header.revision == fixedRev, host.views[detail] === pane,
            abs(y - anchor) <= 0.5
          else { fatalError("window inset moved row from \(anchor) to \(y) at +\(depth)") }
        }
      }
      let back = NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: .command,
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
        context: nil, characters: "[", charactersIgnoringModifiers: "[", isARepeat: false,
        keyCode: 33)!
      guard host.performKeyEquivalent(with: back) else { fatalError("Back refused") }
      until("back to inbox") { find("body") == nil && !list.isHiddenOrHasHiddenAncestor }
      guard host.views[rows] === list, find("open-30") != nil,
        abs(list.mainAxis().offset - 1200) < 1
      else { fatalError("lost list position \(list.mainAxis().offset)") }
    }
    print("Checked list navigation, window cover, toolbar clearance and Back")
  }
}
