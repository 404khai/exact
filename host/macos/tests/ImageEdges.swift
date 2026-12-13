extension MacImageLoader {
  static func checkCancelledStart() {
    let session = URLSession(configuration: .ephemeral)
    defer { session.invalidateAndCancel() }
    let flight = Flight()
    flight.cancelled = true
    let task = session.dataTask(with: URL(fileURLWithPath: "/dev/null"))
    flight.start(task)
    precondition(
      task.state == .canceling || task.state == .completed,
      "The last waiter left a suspended image task")
    precondition(flight.task == nil)
  }

  static func checkRasterFit() throws {
    let png = try Data(contentsOf: URL(fileURLWithPath: "tests/mail/assets/sender.png"))
    func check(_ fit: UInt32, _ w: Int, _ h: Int, _ expectedWidth: Int) throws {
      let image = try decodeCGImage(png, pixels: CGSize(width: w, height: h), fit: fit, scale: 2)
      precondition(image.natural == CGSize(width: 40, height: 20))
      precondition(
        image.cgImage.width == expectedWidth && image.cgImage.height == expectedWidth / 2,
        "Fit \(fit) in \(w) by \(h) decoded \(image.cgImage.width) by \(image.cgImage.height)")
    }
    try check(3, 10, 10, 20)
    try check(0, 10, 10, 20)
    try check(1, 10, 10, 20)
    try check(2, 40, 10, 20)
    try check(5, 40, 10, 20)
    try check(4, 10, 10, 40)
    try check(3, 80, 80, 40)
  }

  static func checkDecodedEviction() throws {
    let source = URL(fileURLWithPath: "tests/mail/assets/sender.png")
    let size = CGSize(width: 40, height: 20)
    let image = try decodeCGImage(Data(contentsOf: source), pixels: size, fit: 0, scale: 1)
    let loader = MacImageLoader(decodedLimit: 2 * image.bytes)
    let local = loader.cacheKey("asset:sender.png", size, 0)
    let remote = loader.cacheKey(source.absoluteString, size, 0)
    let cropped = loader.cacheKey(source.absoluteString, size, 3)
    loader.remember(image, local)
    loader.remember(image, remote)
    loader.loadBundledAsset("sender.png", pixels: size, scale: 1) { result in
      precondition(try! result.get() === image)
    }
    loader.remember(image, cropped)
    precondition(loader.decoded[local] != nil, "A bundled image hit must keep it in memory")
    precondition(loader.decoded[remote] == nil)
    loader.remember(image, remote)
    loader.loadRemote(source, pixels: size, fit: 3, scale: 1) { result in
      precondition(try! result.get() === image)
    }
    loader.remember(image, local)
    precondition(loader.decoded[cropped] != nil, "A remote image hit must keep it in memory")
    precondition(loader.decoded[remote] == nil && !loader.hasPendingLoads)
    loader.remember(image, local)
    precondition(loader.decoded.count == 2 && loader.decodedBytes == 2 * image.bytes)
    loader.expectNoNetwork()
  }

  func checkFreshDiskHit() throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let source = dir.appendingPathComponent("original.png")
    let png = try Data(contentsOf: URL(fileURLWithPath: "tests/mail/assets/sender.png"))
    try diskQueue.sync {
      cacheDir = dir
      let meta = DiskMeta(
        url: source.absoluteString, storedAtWallMs: 0, maxAgeMs: 0,
        noCache: false, mustRevalidate: false, immutable: true)
      try Self.encodeExic(meta: meta, body: png).write(to: diskFile(for: source))
    }
    var received = false
    loadRemote(source, pixels: CGSize(width: 40, height: 20), fit: 0, scale: 1) { result in
      let image = try! result.get()
      precondition(!image.decodedOnMain && image.natural == CGSize(width: 40, height: 20))
      received = true
    }
    let deadline = Date().addingTimeInterval(5)
    while !received && Date() < deadline {
      _ = RunLoop.main.run(mode: .default, before: Date().addingTimeInterval(0.01))
    }
    precondition(received && !hasPendingLoads)
    expectNoNetwork()
  }

  func expectNoNetwork() {
    diskQueue.sync {
      precondition(session == nil, "Local images created a network session")
    }
  }
}

MainActor.assumeIsolated {
  try! MacImageLoader.checkRasterFit()
  try! MacImageLoader.checkDecodedEviction()
  MacImageLoader.checkCancelledStart()
  try! MacImageLoader().checkFreshDiskHit()
  guard #available(macOS 26, *) else { return }
  NSApplication.shared.setActivationPolicy(.accessory)
  let frame = NSMakeRect(100, 100, 600, 400)
  let window = NSWindow(
    contentRect: frame, styleMask: [.titled, .resizable, .fullSizeContentView],
    backing: .buffered, defer: false)
  let root = NSView(frame: frame)
  window.contentView = root
  let rect = NSMakeRect(20, 110, 310, 200)
  let view = SceneImageView(nodeId: 1, frame: rect)
  root.addSubview(view)
  let bitmap = view.layer!.sublayers!.first!
  view.imageEdges = 9
  let loader = MacImageLoader()
  view.configure(
    source: "star", kind: 2, fit: 3, tint: nil, label: "Star", scale: window.backingScaleFactor,
    loader: loader, onNatural: nil)
  loader.expectNoNetwork()
  let bg = view.subviews.compactMap { $0 as? NSBackgroundExtensionView }.first!
  let photo = bg.contentView!
  for height: CGFloat in [10, 20, 0] {
    root.additionalSafeAreaInsets = NSEdgeInsets(top: height, left: 20, bottom: 12, right: 17)
    root.layoutSubtreeIfNeeded()
    precondition(view.frame == rect && view.convert(photo.bounds, from: photo) == view.bounds)
    let top = root.safeAreaInsets.top
    precondition(top >= height && bg.frame == NSMakeRect(-20, -top, 330, 200 + top))
    precondition(bitmap.superlayer === photo.layer && bitmap.contents != nil)
    precondition(bitmap.contentsGravity == .resizeAspectFill && photo.layer!.masksToBounds)
    precondition(!view.layer!.masksToBounds && view.accessibilityLabel() == "Star")
    precondition(view.hitTest(.zero) == nil)
  }
  let wrapper = NSView(frame: root.bounds)
  let first = NSScrollView(frame: root.bounds)
  let second = NSScrollView(frame: root.bounds)
  root.addSubview(first)
  root.addSubview(second)
  first.additionalSafeAreaInsets = NSEdgeInsets(top: 10, left: 0, bottom: 0, right: 0)
  first.documentView = wrapper
  wrapper.addSubview(view)
  root.layoutSubtreeIfNeeded()
  second.documentView = wrapper
  for height: CGFloat in [30, 50] {
    second.additionalSafeAreaInsets = NSEdgeInsets(top: height, left: 0, bottom: 0, right: 0)
    root.layoutSubtreeIfNeeded()
    let edge = view.subviews.compactMap { $0 as? NSBackgroundExtensionView }.first!
    precondition(
      edge.frame.minY == -second.safeAreaInsets.top && second.safeAreaInsets.top >= height)
    precondition(bitmap.superlayer === edge.contentView?.layer && view.frame == rect)
  }
  view.imageEdges = 0
  precondition(bg.superview == nil && bitmap.superlayer === view.layer && bitmap.contents != nil)
  precondition(view.layer!.masksToBounds)
  view.configure(
    source: "assets/next.png", kind: 1, fit: 3, tint: nil, label: "Next",
    scale: window.backingScaleFactor, loader: loader,
    onNatural: nil)
  loader.expectNoNetwork()
  precondition(bitmap.contents == nil, "previous image survived a source change")
  view.imageEdges = 2
  view.resetForRecycle(newId: 2)
  precondition(view.subviews.isEmpty && bitmap.contents == nil && view.imageEdges == 0)
}
