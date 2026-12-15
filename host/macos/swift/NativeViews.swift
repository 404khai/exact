import AppKit

@MainActor func macNativeView(_ kind: UInt32, _ old: NSView?) -> NSView? {
  guard kind == SceneKind.nativeview.rawValue else { return nil }
  return old as? SceneNativeViewContainer ?? SceneNativeViewContainer(frame: .zero)
}

@MainActor func configureMacNativeView(
  _ view: NSView, _ host: SessionView, _ node: ExactSceneNode, _ blocked: Bool
) -> Bool {
  guard let container = view as? SceneNativeViewContainer else { return false }
  container.blocked = blocked
  container.setAccessibilityIdentifier(host.testIds[node.node] ?? "")
  host.syncNativeViewFace(node.node, moduleType: exactModule)
  return true
}

@MainActor func retireMacNativeView(_ view: NSView) {
  (view as? SceneNativeViewContainer)?.teardown()
}

@MainActor func closeMacNativeViews(_ host: SessionView) {
  host.disposeAllNativeViews()
}

extension SessionView {
  // A factory or setProps can emit before the current revision is acknowledged.
  // Recheck the mount when the main queue delivers it, including on row reuse.
  func deliverNativeViewEvent(nodeId: UInt32, kind: SceneNativeEvent, value: String) {
    guard let container = views[nodeId] as? SceneNativeViewContainer,
      let generation = snapshot?.node(nodeId)?.generation
    else { return }
    let nonce = container.nonce
    DispatchQueue.main.async { [weak self, weak container] in
      guard let self, !retired, let container, container.nonce == nonce else { return }
      flushPendingFocusOut()
      guard container.nonce == nonce, views[nodeId] === container else { return }
      _ = postNativeViewInput(nodeId, generation, kind, value)
    }
  }

  func postNativeViewInput(
    _ id: UInt32, _ generation: UInt32, _ kind: SceneNativeEvent, _ value: String
  ) -> Bool {
    guard !retired, let session, let snapshot, snapshot.node(id)?.generation == generation else {
      return false
    }
    let target = ExactSceneTarget(
      revision: snapshot.header.revision, node: id, generation: generation)
    guard postAppNativeEvent(session, target, kind.rawValue, value, snapshot) else { return false }
    take()
    return true
  }
}
