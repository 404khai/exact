import ObjectiveC
import UIKit

@MainActor private final class ListPlacementKey {
  static let token = ListPlacementKey()
}

/// What a list's scroll view applied, per node generation: a reused node starts afresh.
struct AppliedPlacement {
  var generation: UInt32
  var sequence: UInt32
  var run: UInt32
  var total: Double
}

/// The UIKit consumer of windowed lists' placement requests (LLP 1172.002.001 D2, D3),
/// session-scoped on `SessionView` (P12). It applies a request after layout, at most
/// once per sequence of a node generation, and answers it with the offset it observed.
/// A live gesture writes nothing: an end published before the gesture began is
/// cancelled, and a displacement waits for rest.
@MainActor final class ListPlacementHost {
  var lists = Set<UInt32>()
  var applied: [UInt32: AppliedPlacement] = [:]
  var epochs: [UInt32: UInt32] = [:]
  /// Lists under a gesture whose end core has not been told.
  var gestures = Set<UInt32>()
  /// Where a list rested when a gesture first deferred its displacement.
  var deferred: [UInt32: CGFloat] = [:]

  private static func key() -> UnsafeRawPointer {
    UnsafeRawPointer(Unmanaged.passUnretained(ListPlacementKey.token).toOpaque())
  }

  static func on(_ view: SessionView) -> ListPlacementHost {
    if let host = objc_getAssociatedObject(view, key()) as? ListPlacementHost { return host }
    let host = ListPlacementHost()
    objc_setAssociatedObject(view, key(), host, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return host
  }
}

extension SessionView {
  /// Track the lists whose placement rows a revision upserted or removed.
  func noteListPlacements(_ nodes: [UInt32]) {
    guard let snapshot else { return }
    let host = ListPlacementHost.on(self)
    for id in nodes {
      let row: ExactSceneScrollPlacement? = snapshot.row(id, .scrollplacement)
      if row != nil { host.lists.insert(id) } else { host.lists.remove(id) }
    }
  }

  /// A gesture begins a new input epoch for its list, which core stamps on later requests.
  func beginListGesture(_ scroll: UIScrollView) {
    let id = UInt32(clamping: scroll.tag)
    guard views[id] === scroll, let session, let snapshot, let node = snapshot.node(id) else {
      return
    }
    let host = ListPlacementHost.on(self)
    let epoch = (host.epochs[id] ?? 0) &+ 1
    host.epochs[id] = epoch
    host.gestures.insert(id)
    answer(
      session, snapshot, scroll, node.generation,
      (sequence: 0, epoch: epoch, run: 0, applied: 0, cancelled: false))
  }

  /// The gesture rested: the same epoch again ends it in core, after its last report.
  func endListGesture(_ scroll: UIScrollView) {
    let id = UInt32(clamping: scroll.tag)
    let host = ListPlacementHost.on(self)
    guard views[id] === scroll, host.gestures.remove(id) != nil, let session, let snapshot,
      let node = snapshot.node(id)
    else { return }
    answer(
      session, snapshot, scroll, node.generation,
      (sequence: 0, epoch: host.epochs[id] ?? 0, run: 0, applied: 0, cancelled: false))
  }

  /// Apply each outstanding request the shown snapshot carries.
  func applyListPlacements() {
    guard let session, let snapshot else { return }
    let host = ListPlacementHost.on(self)
    var answered = false
    for id in host.lists.sorted() {
      guard let scroll = views[id] as? UIScrollView, let node = snapshot.node(id),
        let row: ExactSceneScrollPlacement = snapshot.row(id, .scrollplacement)
      else { continue }
      var state =
        host.applied[id].flatMap { $0.generation == node.generation ? $0 : nil }
        ?? AppliedPlacement(generation: node.generation, sequence: 0, run: 0, total: 0)
      guard row.sequence > state.sequence else { continue }
      let epoch = host.epochs[id] ?? 0
      let live = scroll.isTracking || scroll.isDragging || scroll.isDecelerating
      let stale = row.kind == 0 && row.input_epoch < epoch
      if live && !stale {
        // A displacement waits for rest; keep where the reader was when it first waited.
        if row.kind == 1, host.deferred[id] == nil { host.deferred[id] = scroll.contentOffset.y }
        continue
      }
      // A reader who moved more than a viewport has left the anchor's window.
      let departed =
        host.deferred.removeValue(forKey: id).map {
          abs(scroll.contentOffset.y - $0) > scroll.bounds.height
        } ?? false
      let cancelled = stale || (row.kind == 1 && departed)
      let inset = scroll.adjustedContentInset
      let start = -inset.top
      let end = max(start, scroll.contentSize.height - scroll.bounds.height + inset.bottom)
      if cancelled {
        // Answer without moving: the request no longer holds.
      } else if row.kind == 0 {
        place(scroll, end, start, end)
      } else {
        let done = state.run == row.run ? state.total : 0
        place(scroll, scroll.contentOffset.y + CGFloat(Double(row.total) - done), start, end)
        (state.run, state.total) = (row.run, Double(row.total))
      }
      state.sequence = row.sequence
      host.applied[id] = state
      answer(
        session, snapshot, scroll, node.generation,
        (
          sequence: row.sequence, epoch: epoch, run: state.run, applied: state.total,
          cancelled: cancelled
        ))
      answered = true
    }
    if answered { DispatchQueue.main.async { [weak self] in self?.take() } }
  }

  private func place(_ scroll: UIScrollView, _ y: CGFloat, _ start: CGFloat, _ end: CGFloat) {
    let y = min(max(y, start), end)
    if y != scroll.contentOffset.y {
      scroll.setContentOffset(CGPoint(x: scroll.contentOffset.x, y: y), animated: false)
    }
  }

  private func answer(
    _ session: UnsafeMutableRawPointer, _ snapshot: Snapshot, _ scroll: UIScrollView,
    _ generation: UInt32,
    _ answer: (sequence: UInt32, epoch: UInt32, run: UInt32, applied: Double, cancelled: Bool)
  ) {
    let h = snapshot.header
    var target = ExactSceneTarget(
      revision: h.revision, node: UInt32(clamping: scroll.tag), generation: generation)
    // The offset a report of this position carries, so its echo is recognised.
    let axis = mainAxis(scroll)
    let offset = max(0, min(axis.maximum, axis.offset))
    if !exact_session_placed(
      session, h.session, h.generation, &target, answer.sequence, answer.epoch, answer.run,
      answer.applied, offset, answer.cancelled)
    {
      refuse(sessionError())
    }
  }
}
