import UIKit
import UniformTypeIdentifiers

struct LocalLinkTransfer {
  let type: String
  let data: String
}

@MainActor
private final class LinkDrag: UIDragInteraction {
  let id: UInt32
  let generation: UInt32

  init(_ host: SessionView, _ node: ExactSceneNode) {
    id = node.node
    generation = node.generation
    super.init(delegate: host)
    isEnabled = true
  }
}

@MainActor
func bindDragLink(_ host: SessionView, _ view: UIView, _ node: ExactSceneNode?) {
  guard view is UIControl else { return }
  let current = view.interactions.first { $0 is LinkDrag } as? LinkDrag
  guard let node, let scene = host.snapshot,
    scene.row(node.node, .dragoffer) as ExactSceneDragOffer? != nil
  else {
    if let current { view.removeInteraction(current) }
    return
  }
  if let current {
    if current.id == node.node && current.generation == node.generation && current.delegate === host
    {
      return
    }
    view.removeInteraction(current)
  }
  view.addInteraction(LinkDrag(host, node))
}

extension SessionView: UIDragInteractionDelegate {
  func dragInteraction(
    _ interaction: UIDragInteraction, itemsForBeginning session: UIDragSession
  ) -> [UIDragItem] {
    guard let window = interaction.view?.window,
      let item = linkDragItem(interaction, at: session.location(in: window))
    else { return [] }
    return [item]
  }

  func linkDragItem(_ interaction: UIDragInteraction, at point: CGPoint) -> UIDragItem? {
    guard let drag = interaction as? LinkDrag,
      linkAtPoint(drag.view, point, drag.id, drag.generation) != nil, let scene = snapshot,
      let offer: ExactSceneDragOffer = scene.row(drag.id, .dragoffer)
    else { return nil }
    var count = 0
    guard
      let base = exact_snapshot_side_text(
        scene.raw, SceneTable.dragoffer.rawValue, UInt64(drag.id), &count)
    else { return nil }
    let bytes = UnsafeBufferPointer(start: base, count: count)
    let (a, b, c) = (Int(offer.plain_end), Int(offer.html_end), Int(offer.type_end))
    guard a <= b, b <= c, c <= count, b > 0,
      let plain = String(bytes: bytes[..<a], encoding: .utf8),
      let type = String(bytes: bytes[b..<c], encoding: .utf8),
      let data = String(bytes: bytes[c...], encoding: .utf8)
    else { return nil }
    // Providers outlive the originating node and the borrowed scene bytes.
    let html = Data(bytes[a..<b])
    let provider = plain.isEmpty ? NSItemProvider() : NSItemProvider(object: plain as NSString)
    if !html.isEmpty {
      provider.registerDataRepresentation(
        forTypeIdentifier: UTType.html.identifier, visibility: .all
      ) { done in
        done(html, nil)
        return nil
      }
    }
    let item = UIDragItem(itemProvider: provider)
    if !type.isEmpty { item.localObject = LocalLinkTransfer(type: type, data: data) }
    return item
  }
}
