struct ExactContentOwnerId {
  var node: UInt32
  var generation: UInt32
}

struct ExactSafeAreaInsets {
  var top, right, bottom, left: Float
}

struct ExactOwnerSample {
  var width, height: Float
  var safe_area: ExactSafeAreaInsets
  var cover: UInt32
}

final class Snapshot {
  var generation: UInt32 = 1
  func node(_ id: UInt32) -> ExactContentOwnerId? {
    ExactContentOwnerId(node: id, generation: generation)
  }
}

final class SessionView {
  let retired = false
  let snapshot: Snapshot? = Snapshot()
  var session: UnsafeMutableRawPointer? { Unmanaged.passUnretained(self).toOpaque() }
  var full = false
  var received: [Float?] = []
}

func exact_session_update_owner(
  _ session: UnsafeMutableRawPointer, _ id: ExactContentOwnerId,
  _ value: UnsafePointer<ExactOwnerSample>?
) -> Int32 {
  let host = Unmanaged<SessionView>.fromOpaque(session).takeUnretainedValue()
  precondition(host.snapshot?.generation == id.generation)
  guard !host.full else { return -2 }
  host.received.append(value?.pointee.width)
  return 1
}

@MainActor func checkDelivery() {
  let host = SessionView()
  let snapshot = host.snapshot!
  let pane = NSView(frame: NSRect(x: 0, y: 0, width: 400, height: 300))
  var reports = AppRouteOwners()
  let owner = snapshot.node(7)!
  func update(_ width: CGFloat?) -> Int32 {
    if let width { pane.setFrameSize(CGSize(width: width, height: 300)) }
    return reports.update(host, owner, content: width == nil ? nil : pane, cover: true)
  }
  precondition(update(400) == 1)
  host.full = true
  precondition(update(410) == -2 && update(420) == -2)
  host.full = false
  reports.retry(host.session!)
  precondition(host.received == [400, 420])
  host.full = true
  precondition(update(440) == -2 && update(420) == 0)
  host.full = false
  reports.retry(host.session!)
  precondition(host.received == [400, 420])
  host.full = true
  precondition(update(nil) == -2)
  host.full = false
  reports.retry(host.session!)
  precondition(update(420) == 1 && update(420) == 0)
  precondition(host.received == [400, 420, nil, 420])
  host.full = true
  precondition(update(nil) == -2)
  snapshot.generation += 1
  reports.retainMounted(snapshot)
  host.full = false
  reports.retry(host.session!)
  precondition(update(nil) == 0)
  reports.update(host, snapshot.node(7)!, content: pane, cover: true)
  precondition(host.received == [400, 420, nil, 420, 420])
}
MainActor.assumeIsolated { checkDelivery() }
