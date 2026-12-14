import UIKit

@MainActor
private func menuState(_ snapshot: Snapshot, _ id: UInt32) -> UInt32 {
  let role: ExactSceneAuthored? = snapshot.row(id, .authored)
  return role?.state ?? 0
}

// Read the current checkmarks when UIKit opens the menu. A change to a
// collection does not replace the bar button or interrupt its presentation.
@MainActor
func barMenu(_ host: SessionView, _ id: UInt32, _ item: UIBarButtonItem) -> UIMenu? {
  guard let invocation: ExactSceneInvocation = host.snapshot?.row(id, .invocation),
    invocation.command == 6
  else { return nil }
  let deferred = UIDeferredMenuElement.uncached { [weak host, weak item] complete in
    guard let host, let item, let window = host.window,
      host.sharingBarItem(id, in: window)?.1 === item,
      let snapshot = host.snapshot, let parent = snapshot.node(id),
      let current: ExactSceneInvocation = snapshot.row(id, .invocation),
      current.command == 6, let menu = snapshot.node(current.target)
    else {
      complete([])
      return
    }
    let actions = snapshot.children(menu.node).compactMap { child -> UIAction? in
      guard let row = snapshot.node(child),
        let part: ExactSceneDialogPart = snapshot.row(child, .dialogpart),
        part.owner == menu.node, part.part == 4
      else { return nil }
      let state = menuState(snapshot, child)
      if state & SceneState.displayNone != 0 { return nil }
      var attributes: UIMenuElement.Attributes = []
      if part.style == 2 { attributes.insert(.destructive) }
      if row.flags & SceneFlag.disabled != 0
        || !snapshot.acceptsTarget(child, generation: row.generation)
      {
        attributes.insert(.disabled)
      }
      let title = snapshot.name(child)
      let checked = state & SceneState.checked != 0
      return UIAction(title: title, attributes: attributes, state: checked ? .on : .off) {
        [weak host, weak item] _ in
        guard let host, let item, item.isEnabled, let window = host.window,
          host.sharingBarItem(id, in: window)?.1 === item,
          let live = host.snapshot,
          live.acceptsTarget(id, generation: parent.generation),
          let binding: ExactSceneInvocation = live.row(id, .invocation),
          binding.target == menu.node, binding.command == 6,
          live.node(menu.node)?.generation == menu.generation,
          live.parent(child) == Int64(menu.node),
          live.acceptsTarget(child, generation: row.generation),
          let node = live.node(child), node.flags & SceneFlag.disabled == 0,
          menuState(live, child) & (SceneState.displayNone | SceneState.checked) == state
            & SceneState.checked,
          live.name(child) == title,
          let target = live.nativeTarget(child)
        else { return }
        host.nativeInput(target, .activate)
      }
    }
    complete(actions)
  }
  return UIMenu(children: [deferred])
}
