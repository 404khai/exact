import Foundation

@MainActor
protocol LocalPreview: AnyObject {
  func finish()
}

final class LocalLinkTransfer {
  let type: String
  let data: String
  @MainActor var preview: LocalPreview?
  @MainActor private(set) var ended = false

  init(type: String, data: String) {
    self.type = type
    self.data = data
  }

  // Release and cancellation are terminal. Detach before a leave can
  // synchronously propose a new path on the same transfer.
  @MainActor func end() -> LocalPreview? {
    ended = true
    defer { preview = nil }
    return preview
  }
}

struct LinkLiftStyle {
  enum Ground: UInt32 {
    case automatic, transparent, background, grouped, secondaryGrouped, tertiaryGrouped
  }

  let ground: Ground
  let inset: CGFloat?
  let radius: CGFloat

  init(_ offer: ExactSceneDragOffer) {
    ground = Ground(rawValue: offer.lift_ground) ?? .automatic
    inset = offer.lift_shape == 0 ? nil : CGFloat(offer.lift_inset)
    radius = CGFloat(offer.lift_radius)
  }

  // A collapsed inset has no outline. Never standardize a negative width
  // into a second rectangle on the other side of the source.
  func outline(in bounds: CGRect, limit: CGSize) -> (CGRect, CGFloat)? {
    guard let inset, inset.isFinite, radius.isFinite, radius >= 0,
      inset > -max(limit.width, limit.height),
      inset * 2 < min(bounds.width, bounds.height)
    else { return nil }
    let box = bounds.insetBy(dx: inset, dy: inset)
    return (box, min(radius, min(box.width, box.height) / 2))
  }
}

struct LinkOffer {
  let style: LinkLiftStyle
  let plain: String
  let html: Data
  let localTransfer: LocalLinkTransfer?
  let dragStart: Bool
  let dragEnd: Bool

  init?(_ scene: Snapshot, _ id: UInt32) {
    guard let offer: ExactSceneDragOffer = scene.row(id, .dragoffer)
    else { return nil }
    var count = 0
    guard
      let base = exact_snapshot_side_text(
        scene.raw, SceneTable.dragoffer.rawValue, UInt64(id), &count)
    else { return nil }
    let bytes = UnsafeBufferPointer(start: base, count: count)
    let (a, b, c) = (Int(offer.plain_end), Int(offer.html_end), Int(offer.type_end))
    guard a <= b, b <= c, c <= count, b > 0,
      let plain = String(bytes: bytes[..<a], encoding: .utf8),
      let type = String(bytes: bytes[b..<c], encoding: .utf8),
      let data = String(bytes: bytes[c...], encoding: .utf8)
    else { return nil }
    // Providers outlive the originating node and the borrowed scene bytes.
    self.plain = plain
    style = LinkLiftStyle(offer)
    dragStart = offer.drag_start != 0
    dragEnd = offer.drag_end != 0
    html = Data(bytes[a..<b])
    localTransfer = type.isEmpty ? nil : LocalLinkTransfer(type: type, data: data)
  }
}

// The provider may outlive the gesture. Tie actions to the native drag session
// and resolve each callback against the same mounted generation.
@MainActor
final class LinkLift {
  private enum Phase { case prepared, dragging, ended }
  private var phase = Phase.prepared
  private let start: Bool
  private let end: Bool
  private let post: (SceneNativeEvent) -> Void

  init?(
    _ offer: LinkOffer, _ host: SessionView, _ scene: Snapshot, _ id: UInt32, _ generation: UInt32
  ) {
    guard offer.dragStart || offer.dragEnd else { return nil }
    start = offer.dragStart
    end = offer.dragEnd
    let owner = scene.header.session
    let epoch = scene.header.generation
    post = { [weak host] kind in
      guard let host, let current = host.snapshot, current.header.session == owner,
        current.header.generation == epoch, current.node(id)?.generation == generation
      else { return }
      host.postLinkDrag(id, generation, kind, current)
    }
  }

  func begin() {
    guard phase == .prepared else { return }
    phase = .dragging
    if start { post(.dragstart) }
  }

  func finish() {
    guard phase == .dragging else { return }
    phase = .ended
    if end { post(.dragend) }
  }
}
