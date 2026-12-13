// Keep the original events for AppKit's input manager, including dead keys and composition.
struct AppShortcutInput {
  private var next: UInt64 = 0
  private var pending: UInt64?
  private enum Input {
    case key(NSEvent)
    case shortcut(UInt32, UInt32)
  }
  private var events: [Input] = []

  mutating func post(
    _ session: UnsafeMutableRawPointer, _ target: ExactSceneTarget, _ snapshot: Snapshot
  ) -> Bool {
    guard let authority = snapshot.authority else { return false }
    if pending != nil {
      events.append(.shortcut(target.node, target.generation))
      return true
    }
    var t = target
    next &+= 1
    guard exact_worker_shortcut(session, &t, authority.raw, next) else { return false }
    pending = next
    return true
  }

  mutating func cancel() {
    pending = nil
    events.removeAll()
  }

  mutating func hold(_ event: NSEvent) -> Bool {
    guard pending != nil else { return false }
    switch event.type {
    case .keyDown, .keyUp:
      events.append(.key(event))
      return true
    case .leftMouseDown, .rightMouseDown, .otherMouseDown:
      cancel()
    default:
      break
    }
    return false
  }

  // Let the window-update drain unwind before an editor can publish another change.
  @MainActor mutating func finish(_ host: SessionView, _ request: UInt64) {
    guard pending == request else { return }
    guard !events.isEmpty, let window = host.window else {
      cancel()
      return
    }
    DispatchQueue.main.async { [weak host, weak window] in
      guard let host, let window, host.shortcutInput.pending == request else { return }
      let inputs = host.shortcutInput.events
      host.shortcutInput.cancel()
      for input in inputs {
        guard !host.retired, host.isWindowKey, host.window === window else { return }
        switch input {
        case .key(let event):
          guard event.window == nil || event.window === window else { return }
          window.sendEvent(event)
        case .shortcut(let node, let generation):
          guard host.snapshot?.acceptsTarget(node, generation: generation) == true,
            host.performAccessiblePress(node, shortcut: true)
          else { return }
        }
      }
    }
  }
}

extension ExactWindow {
  override func sendEvent(_ event: NSEvent) {
    if sessionView?.shortcutInput.hold(event) == true { return }
    super.sendEvent(event)
  }
}
