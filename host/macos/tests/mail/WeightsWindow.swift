class LabelScaleWindow: NSWindow {
  var testScale: CGFloat = 2
  override var backingScaleFactor: CGFloat { testScale }
}

extension ExactMacAppDelegate {
  #if TEST_WORKER_ENGINE
    private func checkPreviewMeasurements() {
      let done = DispatchSemaphore(value: 0)
      DispatchQueue.global(qos: .userInitiated).async {
        defer { done.signal() }
        let worker = WorkerCoreTextMeasurer()
        var run = ExactSceneMeasureRun()
        run.style.size = 13
        run.style.weight = 400
        var paragraph = ExactSceneMeasureParagraph()
        paragraph.clamp = 2
        paragraph.strut.line_height_set = 1
        paragraph.strut.line_height = 16
        func measure(_ i: Int, _ bytes: Int) -> ExactSceneMetrics {
          autoreleasepool {
            var preview = [UInt8](repeating: 65, count: bytes)
            for j in stride(from: 5, to: bytes, by: 6) { preview[j] = 32 }
            preview[bytes - 2] = 65 + UInt8(i / 26)
            preview[bytes - 1] = 65 + UInt8(i % 26)
            run.text_count = UInt32(bytes)
            return withUnsafePointer(to: &run) { ptr in
              preview.withUnsafeBufferPointer {
                worker.measure(.init(start: ptr, count: 1), paragraph, $0, 320)
              }
            }
          }
        }
        func liveBytes() -> Int {
          var stats = malloc_statistics_t()
          malloc_zone_statistics(nil, &stats)
          return Int(stats.size_in_use)
        }
        // Only the hidden suffix varies. Warm the fonts and allocator before sampling.
        let first = measure(0, 16_384)
        precondition(first.width > 0 && first.height == 32)
        let before = liveBytes()
        for i in 1...544 {
          let value = measure(i, i <= 512 ? 16_384 : 131_072)
          precondition(value.width == first.width && value.height == first.height)
          precondition(value.baseline == first.baseline)
        }
        withExtendedLifetime(worker) {
          let growth = liveBytes() - before
          if growth >= 4 * 1024 * 1024 {
            fatalError("long previews left \(growth) extra live bytes")
          }
        }
      }
      done.wait()
    }
  #endif

  @MainActor func exerciseWindow() {
    #if TEST_WORKER_ENGINE
      checkPreviewMeasurements()
    #endif
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView else { fatalError("missing list") }
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func check(_ heavy: Bool, _ scale: CGFloat) {
      let deadline = Date().addingTimeInterval(10)
      while find("caption").flatMap({ host.snapshot?.text($0) }) != (heavy ? "Regular" : "Heavy") {
        if Date() > deadline { fatalError("font update timed out") }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
      window.layoutIfNeeded()
      guard let snapshot = host.snapshot, let bar = find("bar"), let title = find("title-0"),
        macCoreOffMain == expectsWorker
      else { fatalError("missing labels or worker") }
      let labels = snapshot.children(bar)
      precondition(labels.count == 24)
      let available: CGFloat = heavy ? 357 : 2200
      precondition(snapshot.node(bar)?.frame.width == available)
      var x: CGFloat = 0
      var last: CGRect?
      var mismatches = 0
      for id in labels + [title] {
        guard let node = snapshot.node(id), let text = host.views[id] as? SceneTextView,
          let label = text.label
        else { fatalError("missing label") }
        let expected =
          id == title
          ? resolveMacFont(size: 22, weight: heavy ? 501 : 502, slant: 1, numeric: 0)
          : resolveMacFont(size: 13, weight: heavy ? 650 : 425, slant: 0, numeric: 0)
        precondition(label.font.fontName == expected.fontName)
        let line = CTLineCreateWithAttributedString(
          NSAttributedString(string: label.text, attributes: [.font: label.font]))
        let width = ceil(CTLineGetTypographicBounds(line, nil, nil, nil) * scale) / scale
        if node.frame.width != width || text.frame.width != width { mismatches += 1 }
        if id != title {
          if let last {
            if x + width > available {
              guard node.frame.minY >= last.maxY else { fatalError("overlapping rows") }
              x = 0
            } else if node.frame.minY != last.minY {
              fatalError("wrapped before the edge")
            }
          }
          if node.frame.minX != x || node.frame.maxX > available { mismatches += 1 }
          x += width + 5
          last = node.frame
        }
      }
      if mismatches > 0 {
        fatalError(
          "\(mismatches) mismatched widths or origins, final edge \(snapshot.node(labels.last!)!.frame.maxX) vs \(x - 5)"
        )
      }
    }
    check(false, 2)
    let size = host.bounds.size
    func move(_ scale: CGFloat, _ heavy: Bool) {
      let before = host.snapshot!.header.revision
      window.testScale = scale
      host.viewDidChangeBackingProperties()
      let deadline = Date().addingTimeInterval(5)
      while host.snapshot!.header.revision == before && Date() < deadline {
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
      precondition(size == host.bounds.size)
      check(heavy, scale)
    }
    move(1, false)
    move(2, false)
    precondition(host.performAccessiblePress(find("switch")!))
    check(true, 2)
    move(1, true)
    move(2, true)
    move(1, true)
  }
}
