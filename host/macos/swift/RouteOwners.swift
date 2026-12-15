import AppKit

/// Reports belong to a mounted route, even when the content view is reused.
@MainActor
struct AppRouteOwners {
  private struct Allocation: Equatable {
    let size: CGSize
    let safe: NSEdgeInsets
    let cover: Bool

    static func == (lhs: Self, rhs: Self) -> Bool {
      lhs.size == rhs.size && NSEdgeInsetsEqual(lhs.safe, rhs.safe) && lhs.cover == rhs.cover
    }

    var sample: ExactOwnerSample {
      ExactOwnerSample(
        width: Float(size.width), height: Float(size.height),
        safe_area: ExactSafeAreaInsets(
          top: Float(safe.top), right: Float(safe.right),
          bottom: Float(safe.bottom), left: Float(safe.left)), cover: cover ? 1 : 0)
    }
  }

  private struct Report {
    let id: ExactContentOwnerId
    let allocation: Allocation?
  }

  struct Mount {
    let generation: UInt32
    weak var pane: AppRoutePane?
  }

  var mounts: [UInt32: Mount] = [:]
  var hasMounts: Bool { !mounts.isEmpty }

  func pane(_ id: UInt32, _ generation: UInt32) -> NSView? {
    guard let mount = mounts[id], mount.generation == generation else { return nil }
    return mount.pane
  }

  private var admitted: [UInt32: Report] = [:]
  private var pending: [UInt32: Report] = [:]

  mutating func retainMounted(_ snapshot: Snapshot) {
    func mounted(_ report: Report) -> Bool {
      snapshot.node(report.id.node)?.generation == report.id.generation
    }
    mounts = mounts.filter { id, mount in
      mount.pane != nil && snapshot.node(id)?.generation == mount.generation
    }
    admitted = admitted.filter { mounted($0.value) }
    pending = pending.filter { mounted($0.value) }
  }

  // A skipped sample has no result. A submitted sample can return zero
  // and still change how much scroll clearance the document supplies.
  @discardableResult
  mutating func update(
    _ host: SessionView, _ id: ExactContentOwnerId, content: NSView?, cover: Bool
  ) -> Int32? {
    guard let session = host.session, !host.retired,
      host.snapshot?.node(id.node)?.generation == id.generation
    else { return nil }
    var allocation: Allocation?
    if let content {
      let size = content.bounds.size
      let safe = content.safeAreaInsets
      guard size.width > safe.left + safe.right, size.height > safe.top + safe.bottom else {
        return nil
      }
      allocation = Allocation(size: size, safe: safe, cover: cover)
    }
    let previous = admitted[id.node]
    let last = previous?.id.generation == id.generation ? previous?.allocation : nil
    pending[id.node] = nil
    guard allocation != last else { return nil }
    return send(Report(id: id, allocation: allocation), session)
  }

  // A final clear needs a retry even when the next worker wake has no scene.
  mutating func retry(_ session: UnsafeMutableRawPointer) {
    for (_, report) in pending {
      if send(report, session) == -2 { break }
    }
  }

  private mutating func send(_ report: Report, _ session: UnsafeMutableRawPointer) -> Int32 {
    let result: Int32
    if var sample = report.allocation?.sample {
      result = exact_session_update_owner(session, report.id, &sample)
    } else {
      result = exact_session_update_owner(session, report.id, nil)
    }
    pending[report.id.node] = result == -2 ? report : nil
    if result >= 0 { admitted[report.id.node] = report.allocation == nil ? nil : report }
    return result
  }
}

final class AppRoutePane: NSView {
  override var isFlipped: Bool { true }
  var onLayout: (() -> Void)?
  override func layout() {
    super.layout()
    onLayout?()
  }
}
