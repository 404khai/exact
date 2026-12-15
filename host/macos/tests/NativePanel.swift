import AppKit

let exactModule: ExactModule.Type = PanelModule.self

final class PanelModule: ExactModule {
  var live = Set<ObjectIdentifier>()
  var firstRowRetired = false
  var scrolled = false
  var removed = false
  var updated = false
  var auxiliary = false

  override class var views: [String: ExactNativeFactory] {
    [
      "sample-panel": ExactNativeFactory(for: PanelModule.self) { owner, props, events in
        Panel(owner, props["phase"]!, events)
      }
    ]
  }

  override func destroy() {
    if auxiliary {
      precondition(live.isEmpty && !updated)
      print("auxiliary module closed")
      return
    }
    precondition(updated, "expected updated props")
    precondition(removed, "expected temporary view retirement")
    precondition(scrolled, "expected to scroll beyond the first row")
    precondition(live.isEmpty, "expected all instances to be released")
    print("panel module closed")
  }
}

final class Panel: ExactNativeInstance {
  let box = NSView()
  let owner: PanelModule
  let phase: String
  override var view: ExactNativeView { box }

  init(_ owner: PanelModule, _ phase: String, _ events: ExactNativeEvents) {
    self.owner = owner
    self.phase = phase
    super.init(events: events)
    precondition(owner.live.insert(ObjectIdentifier(self)).inserted)
    if phase == "auxiliary" { owner.auxiliary = true }
    if phase == "row-28" {
      precondition(owner.firstRowRetired, "first row must be retired before its replacement mounts")
      owner.scrolled = true
    }
    if phase == "first" {
      events.intrinsicSize(CGSize(width: 200, height: 120))
      events.message("mounted")
    }
  }

  override func setProps(_ props: [String: String]) throws {
    precondition(phase == "first" && props["phase"] == "mounted" && !owner.updated)
    precondition(box.window != nil && box.frame.size == CGSize(width: 200, height: 120))
    owner.updated = true
    checkRebinding()
  }

  // Scene row pairing currently excludes native subtrees. Exercise a same-tag,
  // same-props rebind explicitly as well as scroll retirement in the real list.
  private func checkRebinding() {
    var parent = box.superview
    while let view = parent, !(view is SessionView) { parent = view.superview }
    let session = parent as! SessionView
    let host = NativeViewHost.attached(to: session)!
    let container = SceneNativeViewContainer(frame: .zero)
    func bind(_ id: UInt32) {
      container.configure(
        nodeId: id, tagName: "sample-panel", propsJson: #"{"phase":"reuse"}"#, host: host,
        sessionView: session)
    }
    bind(1)
    let old = container.instance!
    bind(2)
    precondition(container.instance !== old && old.view.superview == nil)
    precondition(!owner.live.contains(ObjectIdentifier(old)))
    old.events.message("stale")
    container.teardown()
  }

  override func destroy() {
    precondition(owner.live.remove(ObjectIdentifier(self)) != nil)
    if phase == "temporary" { owner.removed = true }
    if phase == "first" { precondition(owner.removed) }
    if phase == "row-0" { owner.firstRowRetired = true }
    events.message("stale")
  }
}
