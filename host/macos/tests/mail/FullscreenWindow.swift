extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView else { fatalError("missing window") }
    let dialogs = MacDialogHost(background: false)
    dialogs.host = host
    host.dialogHostStorage = dialogs
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func until(_ label: String, _ ready: () -> Bool) {
      let deadline = Date().addingTimeInterval(8)
      while !ready() {
        if Date() > deadline { fatalError("waiting for \(label)") }
        window.layoutIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    until("inbox") { find("open") != nil }
    let opener = host.views[find("open")!]!
    for retiring in [false, true] {
      precondition(window.makeFirstResponder(opener))
      precondition(host.performAccessiblePress(find("open")!))
      until("preview") { opener.isHiddenOrHasHiddenAncestor && find("ask") != nil }
      precondition(host.performAccessiblePress(find("ask")!))
      until("dialog") { find("finish").flatMap { host.views[$0] }?.window?.sheetParent === window }
      let dialog = host.views[find("finish")!]!.window!
      precondition(host.performAccessiblePress(find("finish")!))
      until("reveal") { !opener.isHiddenOrHasHiddenAncestor }
      if dialog.sheetParent === window && window.firstResponder === opener {
        fatalError("Focus moved behind the closing dialog")
      }
      if retiring {
        // Keep the views alive across the queued dismissal callback.
        host.retireWindow()
        until("retire") { dialog.sheetParent == nil && host.session == nil }
        host.routeSheets.settle(host)
        guard window.firstResponder !== opener else {
          fatalError("Retired host restored focus")
        }
      } else {
        until("focus return") { dialog.sheetParent == nil && window.firstResponder === opener }
      }
    }
  }
}
