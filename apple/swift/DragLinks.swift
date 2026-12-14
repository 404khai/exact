import UIKit
import UniformTypeIdentifiers

@MainActor
private final class LinkDrag: UIDragInteraction {
  let id: UInt32
  let generation: UInt32
  private weak var held: UIDragItem?
  private var owner: UInt64 = 0
  private var epoch: UInt32 = 0

  func hold(_ item: UIDragItem, _ scene: Snapshot) {
    held = item
    owner = scene.header.session
    epoch = scene.header.generation
  }

  func carries(_ item: UIDragItem, _ scene: Snapshot) -> Bool {
    held === item && owner == scene.header.session && epoch == scene.header.generation
      && scene.node(id)?.generation == generation
  }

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
      let item = linkDragItem(interaction, at: session.location(in: window), session: session)
    else { return [] }
    return [item]
  }

  func dragInteraction(_ interaction: UIDragInteraction, sessionWillBegin session: UIDragSession) {
    (session.localContext as? LinkLift)?.begin()
  }

  func dragInteraction(
    _ interaction: UIDragInteraction, session: UIDragSession, didEndWith operation: UIDropOperation
  ) {
    (session.items.first?.localObject as? LocalLinkTransfer)?.end()?.finish()
    (session.localContext as? LinkLift)?.finish()
  }

  func dragInteraction(
    _ interaction: UIDragInteraction, previewForLifting item: UIDragItem, session: UIDragSession
  ) -> UITargetedDragPreview? {
    linkPreview(interaction, item)
  }

  func dragInteraction(
    _ interaction: UIDragInteraction, previewForCancelling item: UIDragItem,
    withDefault defaultPreview: UITargetedDragPreview
  ) -> UITargetedDragPreview? {
    linkPreview(interaction, item)
  }

  func linkPreview(_ interaction: UIDragInteraction, _ item: UIDragItem) -> UITargetedDragPreview? {
    guard let drag = interaction as? LinkDrag, let scene = snapshot, drag.carries(item, scene),
      let view = drag.view, views[drag.id] === view, let window = view.window,
      !view.bounds.isEmpty, !view.isHidden, let parent = view.superview,
      let offer: ExactSceneDragOffer = scene.row(drag.id, .dragoffer)
    else { return nil }
    // Anchor above the scrolling strip, inside its own sheet or route.
    // UIKit can ask again after scrolling, so convert the live center and axes.
    var container = parent
    while !(container.next is UIViewController), let next = container.superview {
      if next === window { break }
      container = next
    }
    let middle = CGPoint(x: view.bounds.midX, y: view.bounds.midY)
    let center = view.convert(middle, to: container)
    let x = view.convert(CGPoint(x: middle.x + 1, y: middle.y), to: container)
    let y = view.convert(CGPoint(x: middle.x, y: middle.y + 1), to: container)
    let transform = CGAffineTransform(
      a: x.x - center.x, b: x.y - center.y, c: y.x - center.x, d: y.y - center.y, tx: 0, ty: 0)
    let determinant = transform.a * transform.d - transform.b * transform.c
    guard determinant.isFinite, determinant != 0 else { return nil }
    let target = UIDragPreviewTarget(container: container, center: center, transform: transform)
    let parameters = UIDragPreviewParameters()
    let style = LinkLiftStyle(offer)
    let (rect, radius) =
      style.outline(in: view.bounds, limit: window.bounds.size)
      ?? (view.bounds, view.layer.cornerRadius)
    if radius > 0 || rect != view.bounds {
      parameters.visiblePath = UIBezierPath(roundedRect: rect, cornerRadius: radius)
    }
    switch style.ground {
    case .automatic: parameters.backgroundColor = view.backgroundColor ?? .clear
    case .transparent: parameters.backgroundColor = .clear
    case .background: parameters.backgroundColor = .systemBackground
    case .grouped: parameters.backgroundColor = .systemGroupedBackground
    case .secondaryGrouped: parameters.backgroundColor = .secondarySystemGroupedBackground
    case .tertiaryGrouped: parameters.backgroundColor = .tertiarySystemGroupedBackground
    }
    return UITargetedDragPreview(view: view, parameters: parameters, target: target)
  }

  func postLinkDrag(_ id: UInt32, _: UInt32, _ kind: SceneNativeEvent, _ scene: Snapshot) {
    guard let target = scene.nativeTarget(id) else { return }
    _ = nativeInput(target, kind)
  }

  func linkDragItem(
    _ interaction: UIDragInteraction, at point: CGPoint, session: UIDragSession? = nil
  ) -> UIDragItem? {
    guard let drag = interaction as? LinkDrag,
      linkAtPoint(drag.view, point, drag.id, drag.generation) != nil, let scene = snapshot,
      let offer = LinkOffer(scene, drag.id)
    else { return nil }
    let plain = offer.plain
    let html = offer.html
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
    item.localObject = offer.localTransfer
    drag.hold(item, scene)
    if let session, let lift = LinkLift(offer, self, scene, drag.id, drag.generation) {
      session.localContext = lift
    }
    return item
  }
}
