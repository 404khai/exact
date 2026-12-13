extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView, let session = host.session else {
      fatalError("missing list")
    }
    precondition(macCoreOffMain == expectsWorker)
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func render(_ index: Int) -> Data {
      let deadline = Date().addingTimeInterval(15)
      while find("folder-\(index)") == nil {
        precondition(Date() < deadline, "missing shaped row \(index)")
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
      window.layoutIfNeeded()
      var pixels = Data()
      for name in ["mail", "folder"] {
        let id = find("\(name)-\(index)")!
        guard let label = host.views[id] as? MacGlyphTextView else {
          fatalError("missing shaped label \(id)")
        }
        let runs = label.decodedLines.flatMap(\.runs)
        precondition(!runs.isEmpty)
        for run in runs where !run.glyphs.isEmpty {
          guard let ref = macTier2FontRef(session, run.faceIndex, run.sizeBits) else {
            fatalError("missing face \(run.faceIndex)")
          }
          let font = Unmanaged<CTFont>.fromOpaque(ref).takeUnretainedValue()
          precondition(Float(CTFontGetSize(font)).bitPattern == run.sizeBits)
        }
        let context = CGContext(
          data: nil, width: 200, height: 70, bitsPerComponent: 8, bytesPerRow: 800,
          space: CGColorSpaceCreateDeviceRGB(),
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        label.draw(label.bounds)
        NSGraphicsContext.restoreGraphicsState()
        let data = context.makeImage()!.dataProvider!.data! as Data
        precondition(data.contains { $0 != 0 })
        pixels.append(data)
      }
      return pixels
    }
    let first = render(0)
    let list = find("rows")!
    let scroll = host.views[list] as! SceneScrollView
    func jump(_ offset: CGFloat) {
      precondition(scriptAppScroll(host, list, offset))
      precondition(scriptAppScrollSettle(host, list))
    }
    jump(scroll.mainAxis().maximum)
    let last = render(79)
    precondition(find("mail-0") == nil && last != first)
    jump(0)
    precondition(render(0) == first)
    try! (first + last).write(to: URL(fileURLWithPath: "pixels"))
  }
}
