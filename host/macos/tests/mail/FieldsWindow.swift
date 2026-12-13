extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView, macCoreOffMain == expectsWorker
    else { fatalError("missing window or wrong owner") }

    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func text(_ name: String) -> String? { find(name).flatMap { host.snapshot?.text($0) } }
    func until(_ label: String, _ ready: () -> Bool) {
      let deadline = Date().addingTimeInterval(4)
      while !ready() {
        if Date() > deadline { fatalError("\(label) received \(text("events") ?? "no events")") }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    // The app appends F for focus, C for change, B for blur, S for submit and j for the list key.
    var events = ""
    func expect(_ suffix: String) {
      events += suffix
      until(events) { text("events") == events }
    }
    func press(_ name: String) {
      guard let id = find(name), host.performAccessiblePress(id) else {
        fatalError("press \(name)")
      }
    }
    func key() {
      host.keyDown(
        with: NSEvent.keyEvent(
          with: .keyDown, location: .zero, modifierFlags: [],
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
          context: nil, characters: "j", charactersIgnoringModifiers: "j", isARepeat: false,
          keyCode: 38)!)
    }
    until("mounted fields") { find("code") != nil }
    guard let field = host.views[find("subject")!] as? SceneTextField,
      let area = (host.views[find("note")!] as? SceneTextAreaScroll)?.textArea,
      let secure = host.views[find("code")!] as? SceneSecureTextField
    else { fatalError("missing editors") }
    press("start")
    expect("F")
    guard let editor = field.activeEditor else { fatalError("missing field editor") }
    editor.insertText("x", replacementRange: NSRange(location: 0, length: 0))
    host.refreshAllAppearances()
    guard editor.string == "x", text("saved-subject") == "" else {
      fatalError("refresh replaced or committed the single-line draft: \(editor.string)")
    }
    press("finish")
    until("return to list") { window.firstResponder === host }
    key()
    expect("CBj")
    precondition(text("saved-subject") == "x")
    guard window.makeFirstResponder(area) else { fatalError("focus note") }
    expect("F")
    area.insertText("海🌊", replacementRange: NSRange(location: 0, length: 0))
    host.refreshAllAppearances()
    guard area.string == "海🌊", text("saved-note") == "" else { fatalError("lost multiline draft") }
    guard window.makeFirstResponder(secure) else { fatalError("focus secure field") }
    expect("CBF")
    precondition(text("saved-note") == "海🌊")
    guard let hidden = secure.currentEditor() as? NSTextView else { fatalError("missing editor") }
    hidden.insertText("7", replacementRange: NSRange(location: 0, length: 0))
    host.refreshAllAppearances()
    guard secure.stringValue == "7" else { fatalError("lost secure draft") }
    guard window.makeFirstResponder(host) else { fatalError("blur secure field") }
    key()
    expect("CBj")
    guard window.makeFirstResponder(field) else { fatalError("refocus") }
    expect("F")
    guard window.makeFirstResponder(host) else { fatalError("blur unchanged field") }
    expect("B")
    press("start")
    expect("F")
    guard let value = field.activeEditor else { fatalError("refocus subject") }
    value.insertText("order", replacementRange: NSRange(location: 0, length: 1))
    value.setSelectedRange(NSRange(location: 1, length: 2))
    press("start")
    host.refreshAllAppearances()
    precondition(value.selectedRange() == NSRange(location: 1, length: 2))
    value.keyDown(
      with: NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
        context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false,
        keyCode: 36)!)
    until("submit must read the committed value") { text("submitted") == "order" }
    guard window.makeFirstResponder(host) else { fatalError("blur after submit") }
    expect("CSB")
    guard window.makeFirstResponder(area) else { fatalError("refocus note") }
    expect("F")
    let end = NSRange(location: area.string.utf16.count, length: 0)
    area.setMarkedText("あ", selectedRange: NSRange(location: 1, length: 0), replacementRange: end)
    host.refreshAllAppearances()
    precondition(area.hasMarkedText() && !host.commitActiveFieldDraft())
    precondition(text("saved-note") == "海🌊")
    area.insertText("愛", replacementRange: area.markedRange())
    host.refreshAllAppearances()
    precondition(host.commitActiveFieldDraft())
    expect("C")
    precondition(text("saved-note") == "海🌊愛")
    guard window.makeFirstResponder(host) else { fatalError("blur after review") }
    expect("B")
    guard let copies = host.views[find("copies")!] as? NSTokenField,
      window.makeFirstResponder(copies), let copy = copies.currentEditor() as? NSTextView
    else { fatalError("focus recipients") }
    expect("F")
    copy.insertText("list@example.test", replacementRange: copy.selectedRange())
    host.refreshAllAppearances()
    precondition(text("saved-copies") == "" && copy.string == "list@example.test")
    precondition(host.commitActiveFieldDraft())
    expect("C")
    precondition(text("saved-copies") == "list@example.test")
    guard window.makeFirstResponder(host) else { fatalError("blur recipients") }
    expect("B")
    key()
    expect("j")
    print("Checked field transitions, worker=\(macCoreOffMain)")
  }
}
