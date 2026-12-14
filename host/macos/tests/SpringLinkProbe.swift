enum SceneFlag { static let disabled: UInt32 = 2 }
enum Table { case href }
struct ExactSceneNode {
  var generation: UInt32 = 1
  var flags: UInt32 = 0
}
struct ExactSceneHref {
  var springload: UInt32 = 1
  var external: UInt32 = 0
}
final class Snapshot {
  var link = ExactSceneHref()
  var published = ExactSceneNode()
  var path = "/first"
  var covered = false
  func row(_ id: UInt32, _ table: Table) -> ExactSceneHref? { link }
  func node(_ id: UInt32) -> ExactSceneNode? { published }
  func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool {
    id == 9 && generation == published.generation
  }
  func inert(_ id: UInt32) -> Bool { covered }
}
func appHrefValue(_ scene: Snapshot, _ id: UInt32) -> String { scene.path }
final class SessionView: NSView {
  var retired = false
  var views: [UInt32: NSView] = [:]
  var snapshot: Snapshot?
  var finishEditing: (() -> Void)?
  func performAccessiblePress(_ id: UInt32, stillEligible: () -> Bool) -> Bool {
    finishEditing?()
    guard stillEligible(), let snapshot else { return false }
    return followAppHref(self, id, snapshot)
  }
}
class SceneBoxView: NSView {
  var pointerEventsNone = false
  var isDisabled = false
  var expandedHitBounds: NSRect { bounds }
}
class SceneControlView: SceneBoxView {
  let nodeId: UInt32 = 9
  var presses = 0
  func enclosingSessionView() -> SessionView? { superview as? SessionView }
  func resetForRecycle(newId: UInt32) {}
}

@MainActor
func followAppHref(_ host: SessionView, _ id: UInt32, _ scene: Snapshot) -> Bool {
  (host.views[id] as! SceneControlView).presses += 1
  return true
}

MainActor.assumeIsolated {
  _ = NSApplication.shared
  let frame = NSRect(x: 0, y: 0, width: 400, height: 520)
  let window = NSWindow(
    contentRect: frame, styleMask: .borderless, backing: .buffered, defer: false)
  let host = SessionView(frame: frame)
  window.contentView = host
  let scene = Snapshot()
  host.snapshot = scene
  let link = AppSceneControl(frame: NSRect(x: 20, y: 80, width: 210, height: 110))
  host.addSubview(link)
  host.views[9] = link

  let point = NSPoint(x: 40, y: 90)
  @MainActor func bind() { bindSpringLink(link, scene.published, scene) }
  @MainActor func start() { precondition(link.updateSpring(1, at: point) == .enabled) }
  @MainActor func activate() { link.activateSpring(1, at: point) }
  bind()
  precondition(link.registeredDraggedTypes.contains(.fileURL))
  let child = NSView(frame: link.bounds)
  link.addSubview(child)
  start()
  link.pointerEventsNone = true
  precondition(host.hitTest(point) === child)
  activate()
  precondition(link.presses == 0, "a hittable child bypassed the link pointer policy")
  precondition(link.updateSpring(1, at: point).isEmpty)
  link.pointerEventsNone = false
  start()
  bind()
  link.activateSpring(2, at: point)
  precondition(link.presses == 0)
  activate()
  activate()
  let continued = link.updateSpring(1, at: point)
  activate()
  precondition(link.presses == 1, "a stationary hover opened the same link twice")
  precondition(continued.isEmpty)
  precondition(link.updateSpring(1, at: .zero).isEmpty)
  start()
  link.frame.origin.y += 200
  activate()
  link.frame.origin.y -= 200
  start()
  scene.covered = true
  activate()
  scene.covered = false
  start()
  scene.published.generation += 1
  activate()
  bind()
  start()
  scene.path = "/second"
  bind()
  activate()
  start()
  link.resetForRecycle(newId: 9)
  bind()
  activate()
  precondition(link.presses == 1)
  start()
  host.finishEditing = { scene.path = "/changed-by-edit" }
  activate()
  precondition(link.presses == 1, "composition changed the destination")
  host.finishEditing = nil
  scene.path = "/caf\u{e9}"
  bind()
  start()
  scene.path = "/cafe\u{301}"
  activate()
  precondition(link.presses == 1, "a different UTF-8 path inherited activation")
  scene.path = "/caf\u{e9}"
  bind()
  start()
  scene.path = "/cafe\u{301}"
  bind()
  activate()
  precondition(link.presses == 1, "changing a path must cancel the dwell")
  start()
  scene.link.springload = 0
  bind()
  activate()
  precondition(link.presses == 1 && link.registeredDraggedTypes.isEmpty)
  precondition(link.updateSpring(1, at: point).isEmpty)
  scene.link.springload = 1
  bind()
  start()
  activate()
  precondition(link.updateSpring(1, at: .zero).isEmpty)
  start()
  activate()
  precondition(link.presses == 3, "leaving and returning should permit another activation")
  precondition(link.updateSpring(2, at: point) == .enabled)

  // AppKit can attach a toolbar during the final focus callback, before the
  // scene has moved the link to the new safe edge.
  window.styleMask = [.titled, .fullSizeContentView]
  window.layoutIfNeeded()
  let top = host.bounds.maxY - host.safeAreaInsets.top
  link.frame.origin.y = top - link.bounds.height
  let held = host.convert(NSPoint(x: link.frame.midX, y: top - 4), to: nil)
  precondition(link.updateSpring(3, at: held) == .enabled)
  host.finishEditing = { window.toolbar = NSToolbar(identifier: "navigation") }
  link.activateSpring(3, at: held)
  precondition(host.hitTest(host.superview!.convert(held, from: nil)) === child)
  precondition(!window.contentLayoutRect.contains(held))
  precondition(link.presses == 3, "link opened through the toolbar")
  precondition(link.updateSpring(4, at: held).isEmpty)
  // Extra safe padding can still contain interactive content.
  host.additionalSafeAreaInsets = NSEdgeInsets(
    top: link.bounds.height, left: 0, bottom: 0, right: 0)
  let exposed = link.convert(NSPoint(x: link.bounds.midX, y: link.bounds.midY), to: nil)
  precondition(window.contentLayoutRect.contains(exposed))
  precondition(!host.safeAreaRect.contains(host.convert(exposed, from: nil)))
  precondition(link.updateSpring(4, at: exposed) == .enabled)
}
