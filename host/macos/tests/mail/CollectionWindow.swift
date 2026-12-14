import Metal
import QuartzCore

extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView, macCoreOffMain == expectsWorker else {
      fatalError("missing collection window or wrong engine")
    }
    func view(_ name: String) -> NSView? {
      host.testIds.first { $0.value == name }.flatMap { host.views[$0.key] }
    }
    func wait(_ name: @autoclosure () -> String, _ ready: () -> Bool) {
      let deadline = Date().addingTimeInterval(8)
      while true {
        window.layoutIfNeeded()
        if ready() { return }
        if Date() > deadline { fatalError("waiting for " + name()) }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    window.setContentSize(NSSize(width: 636, height: 520))
    wait("cards") { view("third") != nil }
    guard let port = view("port") as? SceneScrollView,
      let first = view("first"), let third = view("third")
    else { fatalError("missing cards") }
    func frame(_ item: NSView) -> CGRect { item.convert(item.bounds, to: host) }
    guard let tile = view("tile"), let toggle = host.testIds.first(where: { $0.value == "second" })
    else { fatalError("missing cover tile") }
    func checkCover(_ scale: CGFloat) {
      let card = frame(first)
      let expected = CGRect(
        origin: card.origin,
        size: CGSize(width: card.width * scale, height: card.height * scale))
      wait(
        "cover \(frame(tile)) expected \(expected) parent \(String(describing: tile.superview)) tile \(tile.bounds)"
      ) {
        let actual = frame(tile)
        return abs(actual.minX - expected.minX) <= 0.5 && abs(actual.minY - expected.minY) <= 0.5
          && abs(actual.width - expected.width) <= 0.5
          && abs(actual.height - expected.height) <= 0.5
      }
      precondition(view("tile") === tile && tile.bounds.size == first.bounds.size)
      let inside = NSPoint(x: card.width / 4, y: card.height / 4)
      let outside = NSPoint(x: card.width * 0.75, y: card.height * 0.75)
      func hits(_ point: NSPoint) -> Bool {
        let hit = first.hitTest(first.convert(point, to: first.superview))
        return hit === tile || hit?.isDescendant(of: tile) == true
      }
      precondition(hits(inside) && hits(outside) == (scale == 1))
      if scale == 1 || first.visibleRect.height >= first.bounds.height - 1 {
        guard let bitmap = first.bitmapImageRepForCachingDisplay(in: first.bounds) else {
          fatalError("missing cover pixels")
        }
        first.cacheDisplay(in: first.bounds, to: bitmap)
        func sample(_ x: Int) -> NSColor {
          bitmap.colorAt(x: x * bitmap.pixelsWide / 4, y: bitmap.pixelsHigh / 4)!
            .usingColorSpace(.sRGB)!
        }
        let left = sample(1)
        let right = sample(3)
        guard left.redComponent > 0.8, left.blueComponent < 0.2,
          scale == 1 ? right.redComponent > 0.8 : right.blueComponent > 0.8
        else { fatalError("scale \(scale) left \(left) right \(right)") }
      }
    }
    func checkMotion() {
      guard let cover = view("cover")?.layer, let pivot = view("pivot")?.layer,
        let slide = view("slide")?.layer,
        let reverse = host.testIds.first(where: { $0.value == "third" }),
        let resize = host.testIds.first(where: { $0.value == "resize" }),
        let stop = host.testIds.first(where: { $0.value == "stop" })
      else { fatalError("missing motion views") }
      // The background window has no screen compositor. Attach the real
      // AppKit layer tree to an offscreen Core Animation destination.
      var root = cover
      while let parent = root.superlayer { root = parent }
      let descriptor = MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: .bgra8Unorm, width: Int(root.bounds.width), height: Int(root.bounds.height),
        mipmapped: false)
      descriptor.usage = [.renderTarget, .shaderRead, .shaderWrite]
      guard let texture = MTLCreateSystemDefaultDevice()?.makeTexture(descriptor: descriptor) else {
        fatalError("missing offscreen render target")
      }
      let renderer = CARenderer(mtlTexture: texture)
      renderer.layer = root
      renderer.bounds = root.bounds
      // Advance the layer tree explicitly so a busy worker cannot run out
      // the 350 ms transition before the resize and reversal reach AppKit.
      let speed = root.speed
      let offset = root.timeOffset
      root.speed = 0
      root.timeOffset = 1
      defer {
        renderer.layer = nil
        root.timeOffset = offset
        root.speed = speed
      }
      func present() {
        CATransaction.flush()
        renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
        renderer.addUpdate(renderer.bounds)
        renderer.render()
        renderer.endFrame()
      }
      present()
      let key = "exact.transform.scale.x"
      let keys = [
        key, "exact.transform.scale.y", "exact.position.x", "exact.position.y", "exact.opacity",
      ]
      func idle() -> Bool {
        keys.allSatisfy { cover.animation(forKey: $0) == nil && pivot.animation(forKey: $0) == nil }
      }
      let id = host.testIds.first { $0.value == "cover" }!.key
      precondition(idle())
      precondition(host.performAccessiblePress(toggle.key))
      wait("expanded model") { abs(pivot.affineTransform().a - 1) < 0.01 }
      if NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
        precondition(idle())
      } else {
        guard let scale = cover.animation(forKey: key) as? CABasicAnimation,
          abs(scale.duration - 0.35) < 0.001
        else { fatalError("missing cover transition") }
        for name in keys {
          guard let animation = pivot.animation(forKey: name) as? CABasicAnimation,
            animation.beginTime == scale.beginTime, animation.duration == scale.duration
          else {
            fatalError("pivot clock \(name), keys \(String(describing: pivot.animationKeys()))")
          }
        }
        guard
          let move = slide.animation(forKey: "exact.transform.translation.x") as? CABasicAnimation,
          abs(move.duration - 0.7) < 0.001, move.beginTime == scale.beginTime,
          let delta = move.fromValue as? NSNumber, delta.doubleValue == -60,
          let centre = slide.animation(forKey: "exact.position.x") as? CABasicAnimation,
          centre.duration == scale.duration, (centre.fromValue as? NSNumber)?.doubleValue == 20
        else {
          fatalError(
            "combined scale and translation clocks \(String(describing: slide.animationKeys()))")
        }
        root.timeOffset += 0.12
        wait("intermediate pivot") {
          present()
          guard let face = pivot.presentation(), let corner = cover.presentation() else {
            return false
          }
          let s = face.affineTransform().a
          guard s > 0.55 && s < 0.96 else { return false }
          guard abs(corner.position.x - cover.position.x) < 0.5,
            abs(corner.position.y - cover.position.y) < 0.5,
            abs(corner.affineTransform().a - s) < 0.02
          else {
            fatalError(
              "cover moved \(corner.position) vs \(cover.position), scale \(corner.affineTransform().a) vs \(s)"
            )
          }
          precondition(abs(face.position.x + 120 * s - pivot.position.x - 120) < 1)
          precondition(abs(face.position.y + 100 * s - pivot.position.y - 100) < 1)
          precondition(face.opacity > 0.25 && face.opacity < 1)
          guard let moving = slide.presentation() else { return false }
          let matrix = moving.affineTransform()
          let translated = moving.position.x + 40 * matrix.a + matrix.tx - slide.position.x - 40
          guard abs(matrix.a - s) < 0.02, translated > -60, translated < -30 else {
            fatalError(
              "combined motion \(matrix) at \(moving.position), displacement \(translated)")
          }
          return true
        }
      }
      precondition(host.performAccessiblePress(resize.key))
      wait("resized pivot") { pivot.bounds.width == 240 }
      present()
      if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
        guard let face = pivot.presentation() else { fatalError("missing resized presentation") }
        let error = face.position.x + 240 * face.affineTransform().a - pivot.position.x - 240
        guard abs(error) < 1 else { fatalError("pivot drift on resize: \(error)") }
        precondition(pivot.animation(forKey: key) == nil)
        precondition(pivot.animation(forKey: "exact.opacity") != nil)
      }
      precondition(host.performAccessiblePress(reverse.key))
      wait("reverse model") { abs(pivot.affineTransform().a - 0.5) < 0.01 }
      if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
        guard let animation = cover.animation(forKey: key) as? CABasicAnimation,
          let value = animation.fromValue as? NSNumber, value.doubleValue > 0.5,
          value.doubleValue < 1
        else { fatalError("reversal did not start at the displayed scale") }
      }
      precondition(host.performAccessiblePress(stop.key))
      wait("cancelled playback") {
        let row: ExactSceneTransform? = host.snapshot?.row(id, .transform)
        return row?.scale_timing.duration == 0 && idle() && pivot.bounds.width == 120
          && slide.animation(forKey: "exact.transform.translation.x") == nil
      }
      checkCover(0.5)
    }
    let clip = port.contentView
    let original = host.additionalSafeAreaInsets
    var offset: CGFloat = 0
    for (left, right) in [(0, 0), (0, 62), (84, 0), (30, 62), (0, 0)] {
      var extra = original
      extra.left = CGFloat(left)
      extra.right = CGFloat(right)
      host.additionalSafeAreaInsets = extra
      let room = CGFloat(636 - left - right - 52)
      let count = floor((room + 14) / 174)
      let width = (room + 14) / count - 14
      func describe() -> String {
        "safe \(host.safeAreaInsets) port \(frame(port)) \(port.safeAreaInsets) first \(frame(first)) third \(frame(third)) clip \(clip.bounds) range \(clip.scrollRange) insets \(port.contentInsets) scroller \(port.scrollerInsets)"
      }
      wait(describe()) {
        abs(frame(first).width - width) <= 0.5 && abs(frame(first).minX - extra.left - 26) <= 0.5
      }
      let safe = host.safeAreaInsets
      guard safe.left == extra.left, safe.right == extra.right, safe.top > 0,
        port.automaticallyAdjustsContentInsets == (left == 0 && right == 0),
        port.contentInsets.left == 0, port.contentInsets.right == 0,
        port.scrollerInsets.left == safe.left, port.scrollerInsets.right == safe.right,
        abs(frame(first).minY + offset - safe.top) <= 0.5,
        abs(clip.scrollPosition.y - offset) <= 0.5,
        clip.scrollRange.width <= 0.5, abs(clip.scrollPosition.x) <= 0.5,
        abs(frame(first).height - width) <= 0.5,
        (abs(frame(third).minY - frame(first).minY) <= 0.5) == (count == 3),
        view("first") === first, view("port") === port
      else { fatalError(describe()) }
      checkCover(0.5)
      if offset == 0 {
        checkMotion()
        precondition(host.performAccessiblePress(toggle.key))
        checkCover(1)
        precondition(host.performAccessiblePress(toggle.key))
        wait("inverted cover") {
          let origin = tile.convert(CGPoint.zero, to: first)
          let far = tile.convert(NSPoint(x: tile.bounds.width, y: tile.bounds.height), to: first)
          return abs(origin.x) < 0.5 && abs(origin.y) < 0.5
            && abs(far.x + first.bounds.width / 2) < 0.5
            && abs(far.y + first.bounds.height / 2) < 0.5
        }
        precondition(host.performAccessiblePress(toggle.key))
        wait("collapsed cover") { tile.isHiddenOrHasHiddenAncestor }
        precondition(host.performAccessiblePress(toggle.key))
        checkCover(0.5)
        offset = 103
        clip.scrollToPosition(NSPoint(x: 0, y: offset))
        port.reflectScrolledClipView(clip)
        window.layoutIfNeeded()
        precondition(abs(clip.scrollPosition.y - offset) <= 0.5)
      }
    }
    window.setContentSize(NSSize(width: 1120, height: 520))
    guard let open = host.testIds.first(where: { $0.value == "open" }) else {
      fatalError("missing detail action")
    }
    precondition(host.performAccessiblePress(open.key))
    for width: CGFloat in [1120, 1240, 1120] {
      window.setContentSize(NSSize(width: width, height: 520))
      let detailWidth = width - 280
      let x = 280 + detailWidth / 4
      func splitState() -> String {
        let projected =
          host.snapshot?.entries.map { e in
            "\(e.column) node \(e.node) \(String(describing: host.snapshot?.node(e.node)?.frame))"
          } ?? []
        return
          "split at \(x), detail \(String(describing: view("detail")?.frame)), port \(frame(port)), plan \(projected)"
      }
      wait(splitState()) {
        guard let detail = view("detail") else { return false }
        return abs(frame(detail).minX - x) <= 0.5
          && abs(frame(detail).width - detailWidth / 2) <= 0.5
      }
    }
  }
}
