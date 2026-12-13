extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView else { fatalError("missing list") }
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func check(_ index: Int) {
      let deadline = Date().addingTimeInterval(15)
      while find("square-\(index)") == nil {
        precondition(Date() < deadline, "missing font row")
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
      window.layoutIfNeeded()
      let scale = window.backingScaleFactor
      for (prefix, name) in [
        ("square", "FlowSquare-Regular"), ("serif", "Georgia-BoldItalic"),
        ("mono", "Menlo-Regular"),
        ("fixed", resolveMacFont(size: 18, weight: 400, slant: 0, numeric: 0, family: 6).fontName),
        ("round", resolveMacFont(size: 18, weight: 425, slant: 0, numeric: 0, family: 7).fontName),
        ("book", resolveMacFont(size: 21, weight: 500, slant: 1, numeric: 0, family: 4).fontName),
        ("digits", resolveMacFont(size: 18, weight: 400, slant: 0, numeric: 1).fontName),
        ("fallback", "FlowSquare-Regular"),
        ("system", resolveMacFont(size: 13, weight: 425, slant: 0, numeric: 0).fontName),
        ("stack", resolveMacFont(size: 13, weight: 550, slant: 1, numeric: 0).fontName),
      ] {
        guard let id = find("\(prefix)-\(index)"), let node = host.snapshot?.node(id),
          let label = (host.views[id] as? SceneTextView)?.label
        else { fatalError("missing label \(prefix)") }
        guard label.font.fontName == name else {
          fatalError("expected \(name), drew \(label.font.fontName)")
        }
        let line = CTLineCreateWithAttributedString(
          NSAttributedString(string: label.text, attributes: [.font: label.font]))
        if prefix == "fallback" {
          let runs = CTLineGetGlyphRuns(line) as! [CTRun]
          let attrs = CTRunGetAttributes(runs.last!) as NSDictionary
          let last = attrs[kCTFontAttributeName] as! CTFont
          precondition(CTFontCopyPostScriptName(last) as String == "Menlo-Regular")
        }
        let width = Float(ceil(CTLineGetTypographicBounds(line, nil, nil, nil) * scale) / scale)
        if prefix == "digits" {
          let nines = CTLineCreateWithAttributedString(
            NSAttributedString(string: "9999999", attributes: [.font: label.font]))
          precondition(
            width == Float(ceil(CTLineGetTypographicBounds(nines, nil, nil, nil) * scale) / scale))
        }
        guard abs(node.width - width) < 0.01 else {
          fatalError("\(name) expected \(width), got \(node.width)")
        }
      }
    }
    check(0)
    for (name, reference, expected) in [
      ("normal", "space", "One Two"), ("nowrap", "space", "One Two"),
      ("lines", "break", "One\nTwo"), ("wrap", "break", "One\nTwo"),
      ("vertical", "break", "One\u{b}Two"), ("collapsed", "space", "One Two"),
      ("page", "break", "One\u{c}Two"), ("next", "break", "One\u{85}Two"),
      ("line", "break", "One\u{2028}Two"), ("paragraph", "break", "One\u{2029}Two"),
    ] {
      let id = find(name)!
      let view = host.views[id] as! SceneTextView
      let node = host.snapshot!.node(id)!
      let other = host.snapshot!.node(find(reference)!)!
      precondition(view.label?.text == expected, "wrong displayed text for \(name)")
      if node.width != other.width || node.height != other.height {
        let sizes = "\(node.width) × \(node.height) vs \(other.width) × \(other.height)"
        FileHandle.standardError.write(Data("\(name) vs \(reference) measured \(sizes)\n".utf8))
        fatalError("line endings changed the measured size")
      }
    }
    let list = find("rows")!
    let scroll = host.views[list] as! SceneScrollView
    precondition(scriptAppScroll(host, list, scroll.mainAxis().maximum))
    precondition(scriptAppScrollSettle(host, list))
    check(79)
    precondition(find("square-0") == nil)
    precondition(macCoreOffMain == expectsWorker)
    print("Checked bundled, installed and fallback fonts on original and recycled rows")
  }
}
