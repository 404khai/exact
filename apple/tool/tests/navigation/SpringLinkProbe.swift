import UIKit

enum SceneFlag { static let disabled: UInt32 = 2 }
enum Table { case href }
struct ExactSceneNode {
  let node: UInt32 = 9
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
    id == published.node && generation == published.generation
  }
  func inert(_ id: UInt32) -> Bool { covered }
  func hrefValue(_ id: UInt32) -> String { path }
}
final class SessionView: UIView {
  var snapshot: Snapshot?
  var views: [UInt32: UIView] = [:]
  var presses = 0
  func followHref(_ id: UInt32) -> Bool {
    precondition(id == 9)
    presses += 1
    return true
  }
}

@main
enum Probe {
  @MainActor static func main() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 350, height: 600))
    let host = SessionView(frame: window.bounds)
    window.addSubview(host)
    window.isHidden = false
    let scroll = UIScrollView(frame: host.bounds.insetBy(dx: 0, dy: 60))
    scroll.contentSize = CGSize(width: 350, height: 1000)
    host.addSubview(scroll)
    let control = UIControl(frame: CGRect(x: 20, y: 40, width: 200, height: 80))
    let scene = Snapshot()
    host.snapshot = scene
    host.views[9] = control
    scroll.addSubview(control)
    let unrelated = UISpringLoadedInteraction { _, _ in }
    control.addInteraction(unrelated)
    func bind() { bindSpringLink(host, control, scene.published) }
    func installed() -> UISpringLoadedInteraction? {
      control.interactions.compactMap { $0 as? UISpringLoadedInteraction }
        .first { $0.interactionBehavior is SpringLink }
    }
    bind()
    let interaction = installed()!
    let behavior = interaction.interactionBehavior as! SpringLink
    bind()
    precondition(installed() === interaction)
    let point = CGPoint(x: 70, y: 140)
    func activate() { behavior.activate(interaction, at: point) }
    activate()
    precondition(host.presses == 1)
    control.isUserInteractionEnabled = false
    activate()
    control.isUserInteractionEnabled = true
    scroll.contentOffset.y = 120
    activate()
    scroll.contentOffset.y = 0
    let overlay = UIView(frame: host.bounds)
    host.addSubview(overlay)
    activate()
    overlay.removeFromSuperview()
    scene.covered = true
    activate()
    scene.covered = false
    scene.published.flags = SceneFlag.disabled
    activate()
    scene.published.flags = 0
    scene.published.generation += 1
    activate()
    scene.published.generation -= 1
    scene.path = "/second"
    activate()
    bind()
    precondition(installed() !== interaction)
    scene.path = "/first"
    activate()
    precondition(host.presses == 1)
    scene.path = "/caf\u{e9}"
    bind()
    let first = installed()!
    let firstBinding = first.interactionBehavior as! SpringLink
    scene.path = "/cafe\u{301}"
    firstBinding.activate(first, at: point)
    precondition(host.presses == 1, "a different UTF-8 path inherited activation")
    bind()
    precondition(installed() !== first)
    scene.link.springload = 0
    bind()
    precondition(installed() == nil)
    scene.link.springload = 1
    bind()
    precondition(installed() != nil)
    bindSpringLink(host, control, nil)
    precondition(installed() == nil && unrelated.view === control)
    print("Spring link passed")
  }
}
