/// Keep the old model only through the current commit. AppKit owns the
/// destination and Core Animation owns any intermediate value.
@MainActor struct MacTransitions {
  private struct Before {
    let view: NSView
    let generation: UInt32
    let row: ExactSceneTransform
    let opacity: CGFloat
    let size: CGSize
    let position: CGPoint
  }
  private var prior: [UInt32: Before] = [:]

  init(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision) {
    func capture(_ id: UInt32) {
      guard prior[id] == nil, let view = host.views[id],
        let node = snapshot.node(id),
        let row: ExactSceneTransform = snapshot.row(id, .transform), row.transitions != 0
      else { return }
      prior[id] = Before(
        view: view, generation: node.generation, row: row, opacity: view.alphaValue,
        size: view.bounds.size, position: view.layer?.position ?? .zero)
    }
    if revision.header.whole != 0 {
      for id in host.views.keys { capture(id) }
    } else {
      for row in revision.transforms { capture(row.node) }
      for row in revision.effects { capture(row.node) }
      for removal in revision.removals
      where removal.table == SceneTable.transform.rawValue
        || removal.table == SceneTable.effect.rawValue
      {
        capture(UInt32(truncatingIfNeeded: removal.key))
      }
    }
  }

  // The old correction is expressed in the old box. Settle both channels
  // together before placing the new bounds. Other property clocks continue.
  static func settleScale(_ view: NSView) {
    guard let layer = view.layer, layer.animation(forKey: "exact.transform.scale.x") != nil else {
      return
    }
    for key in ["transform.scale.x", "transform.scale.y", "position.x", "position.y"] {
      layer.removeAnimation(forKey: "exact." + key)
    }
  }

  static func reset(_ view: NSView) {
    settleScale(view)
    for key in ["transform.translation.x", "transform.translation.y", "opacity"] {
      view.layer?.removeAnimation(forKey: "exact." + key)
    }
  }

  func apply(_ host: SessionView, _ snapshot: Snapshot) {
    guard !prior.isEmpty else { return }
    let reduced = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    let time = CACurrentMediaTime()
    for (id, old) in prior {
      let view = old.view
      guard !reduced, host.views[id] === view, let layer = view.layer,
        snapshot.node(id)?.generation == old.generation,
        let row: ExactSceneTransform = snapshot.row(id, .transform),
        row.transitions == old.row.transitions, row.scale > 0, old.row.scale > 0
      else {
        Self.reset(view)
        continue
      }
      let now = layer.convertTime(time, from: nil)
      func update(
        _ key: String, _ from: CGFloat, _ to: CGFloat, _ timing: ExactSceneTransitionTiming,
        relativeTo base: CGFloat? = nil
      ) {
        let name = "exact." + key
        if timing.duration + timing.delay <= 0 {
          layer.removeAnimation(forKey: name)
          return
        }
        guard from != to else { return }
        var start = from
        if layer.animation(forKey: name) != nil,
          let live = layer.presentation()?.value(forKeyPath: key) as? NSNumber
        {
          let displayed = CGFloat(live.doubleValue)
          start = base.map { from + displayed - $0 } ?? displayed
        }
        let animation = timing.animation(key, from: start, to: to, now: now)
        animation.isAdditive = base != nil
        layer.add(animation, forKey: name)
      }
      if row.transitions & 2 != 0 {
        update("opacity", old.opacity, view.alphaValue, row.opacity_timing)
      }
      // Keep the scale correction and authored translation on separate
      // channels. Both add offsets to the new model, so the window or split
      // may move without the presentation fighting its layout.
      let size = view.bounds.size
      if row.transitions & 1 != 0, size == old.size {
        update("transform.scale.x", CGFloat(old.row.scale), CGFloat(row.scale), row.scale_timing)
        update("transform.scale.y", CGFloat(old.row.scale), CGFloat(row.scale), row.scale_timing)
        let timing = row.scale_timing
        if old.row.scale != row.scale || timing.duration + timing.delay <= 0 {
          let delta = CGFloat(row.scale - old.row.scale) / 2
          let pivot = row.transitions & 32 != 0
          let x =
            pivot ? old.row.offsetX(old.size.width) - row.offsetX(size.width) : size.width * delta
          let y =
            pivot
            ? old.row.offsetY(old.size.height) - row.offsetY(size.height) : size.height * delta
          update("position.x", x, 0, timing, relativeTo: old.position.x)
          update("position.y", y, 0, timing, relativeTo: old.position.y)
        }
      }
      if row.transitions & 4 != 0 {
        let x =
          CGFloat(old.row.tx - row.tx) + CGFloat(old.row.tx_pct - row.tx_pct) * 0.01 * size.width
        let y =
          CGFloat(old.row.ty - row.ty) + CGFloat(old.row.ty_pct - row.ty_pct) * 0.01 * size.height
        update("transform.translation.x", x, 0, row.translate_timing, relativeTo: 0)
        update("transform.translation.y", y, 0, row.translate_timing, relativeTo: 0)
      }
    }
  }
}
