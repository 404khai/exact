// The app owns the primary window. Only a user close makes it eligible for Dock reopen.
struct MacKeptWindow {
  weak var window: ExactWindow?
  @MainActor var active: Bool { window?.sessionView?.retired == false }
}

@MainActor func hideMacWindowOnClose(_ window: ExactWindow) -> Bool {
  guard let host = window.sessionView, host.isPrimaryWindow, !host.retired,
    let delegate = NSApp.delegate as? ExactMacAppDelegate,
    let options = Bundle.main.object(forInfoDictionaryKey: "ExactWindow") as? [String: Any],
    options["keepRunning"] as? Bool == true || hasMacStatusItems(host)
  else { return false }
  delegate.keptWindow.window = window
  window.orderOut(nil)
  return true
}

extension ExactMacAppDelegate: NSWindowDelegate {
  // A standalone window has no registry to handle the delegate callbacks.
  func windowShouldClose(_ sender: NSWindow) -> Bool {
    guard let window = sender as? ExactWindow else { return true }
    return !hideMacWindowOnClose(window)
  }

  func windowWillClose(_ notification: Notification) {
    guard let window = notification.object as? ExactWindow, let host = window.sessionView
    else { return }
    deactivateAppWindowMenus(host)
    host.retireWindow()
    releasePrimaryWindow(window)
  }

  @MainActor func applicationShouldHandleReopen(
    _ sender: NSApplication, hasVisibleWindows flag: Bool
  ) -> Bool {
    guard keptWindow.active, let window = keptWindow.window else { return true }
    keptWindow.window = nil
    if !ProcessInfo.processInfo.arguments.contains("--exact-background") {
      if window.isMiniaturized { window.deminiaturize(nil) }
      window.makeKeyAndOrderFront(nil)
    }
    return false
  }
}
