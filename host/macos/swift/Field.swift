import AppKit
import Foundation

/// Single-line (`NSTextField` / `NSSecureTextField`) and multiline (`NSTextView`) inputs on macOS
/// implementing Exact 2's battle-tested AppKit editor lessons (`Traps 12, 13, 14, 15, 18`):
/// - Never overrides `draw(_:)` on `FieldEditor` or `SceneTextAreaView` (stays on TextKit 2).
/// - Tracks `currentEditor()?.hasMarkedText()` on `NSTextField`'s shared field editor and holds
///   controlled `value` updates in `pendingValue` until IME composition ends.
/// - Implements explicit `undo:` / `redo:` on multiline `SceneTextAreaView` backed by its own
///   `UndoManager` so ⌘Z never hits the empty `NSWindow` undo manager.
/// - Never touches `field.alignment` / `placeholderString` while `currentEditor() != nil` without
///   preserving editing state, and clamps selection ranges after `makeFirstResponder`.

// A refresh owns only the settings the app changed. A newly attached shared
// editor takes all five from its field, independent of its previous owner.
struct MacWritingSettings: Equatable {
  let quotes: Bool
  let dashes: Bool
  let replacements: Bool
  let correction: Bool
  let spelling: Bool

  init(_ hints: MacFieldHints?) {
    let enabled = (hints?.correctionOff ?? 0) == 0
    let disabled = hints?.substitutionsOff ?? 0
    quotes = enabled && disabled & 1 == 0
    dashes = enabled && disabled & 2 == 0
    replacements = enabled && disabled & 4 == 0
    spelling = (hints?.spellingOff ?? 0) == 0
    correction = enabled && spelling
  }

  @MainActor func apply(to editor: @autoclosure () -> NSTextView?, replacing old: Self? = nil) {
    guard self != old, let view = editor() else { return }
    if old?.quotes != quotes && view.isAutomaticQuoteSubstitutionEnabled != quotes {
      view.isAutomaticQuoteSubstitutionEnabled = quotes
    }
    if old?.dashes != dashes && view.isAutomaticDashSubstitutionEnabled != dashes {
      view.isAutomaticDashSubstitutionEnabled = dashes
    }
    if old?.replacements != replacements && view.isAutomaticTextReplacementEnabled != replacements {
      view.isAutomaticTextReplacementEnabled = replacements
    }
    if old?.correction != correction && view.isAutomaticSpellingCorrectionEnabled != correction {
      view.isAutomaticSpellingCorrectionEnabled = correction
    }
    if old?.spelling != spelling && view.isContinuousSpellCheckingEnabled != spelling {
      view.isContinuousSpellCheckingEnabled = spelling
    }
  }
}

/// Custom cell snapping single-line baseline to backing pixels so focus does not shift text
/// upward by 0.5–1 pt on Retina displays (`Exact2 #3902`, `Trap 13`).
final class SceneTextFieldCell: NSTextFieldCell {
  // The first keystroke can precede controlTextDidBeginEditing.
  override func setUpFieldEditorAttributes(_ textObj: NSText) -> NSText {
    let editor = super.setUpFieldEditorAttributes(textObj)
    if let field = controlView as? SceneTextField, let view = editor as? NSTextView {
      MacWritingSettings(field.fieldHints).apply(to: view)
    }
    return editor
  }

  private func snappedTextRect(forBounds rect: NSRect) -> NSRect {
    let scale = controlView?.window?.backingScaleFactor ?? 2.0
    let textH = cellSize(forBounds: NSRect(x: 0, y: 0, width: max(1, rect.width), height: 1000))
      .height
    let y = floor(((rect.height - textH) * 0.5) * scale + 0.5) / scale
    return NSRect(
      x: rect.minX + 12, y: max(rect.minY, y), width: max(0, rect.width - 24), height: textH)
  }

  override func drawingRect(forBounds rect: NSRect) -> NSRect {
    isBezeled || isBordered ? super.drawingRect(forBounds: rect) : snappedTextRect(forBounds: rect)
  }

  override func edit(
    withFrame rect: NSRect, in controlView: NSView, editor textObj: NSText, delegate: Any?,
    event: NSEvent?
  ) {
    let target = (isBezeled || isBordered) ? rect : snappedTextRect(forBounds: rect)
    super.edit(
      withFrame: target, in: controlView, editor: textObj, delegate: delegate, event: event)
  }

  override func select(
    withFrame rect: NSRect, in controlView: NSView, editor textObj: NSText, delegate: Any?,
    start selStart: Int, length selLength: Int
  ) {
    let target = (isBezeled || isBordered) ? rect : snappedTextRect(forBounds: rect)
    super.select(
      withFrame: target, in: controlView, editor: textObj, delegate: delegate,
      start: selStart, length: selLength)
  }
}

final class SceneTextField: NSTextField, NSTextFieldDelegate {
  let nodeId: UInt32
  weak var host: SessionView?
  var isReadOnly = false
  var writingValue = false
  var leavingFocus = false
  var pendingValue: String?
  var lastAuthoredValue: String = ""
  var changeOnly = false
  var fieldHints: MacFieldHints? {
    didSet {
      MacWritingSettings(fieldHints).apply(
        to: activeEditor, replacing: MacWritingSettings(oldValue))
    }
  }
  private var deferredAlignment: NSTextAlignment?

  init(nodeId: UInt32, frame: NSRect = .zero) {
    self.nodeId = nodeId
    super.init(frame: frame)
    cell = SceneTextFieldCell(textCell: "")
    isEditable = true
    isSelectable = true
    isBezeled = true
    bezelStyle = .roundedBezel
    drawsBackground = true
    usesSingleLineMode = true
    lineBreakMode = .byTruncatingTail
    focusRingType = .default
    delegate = self
  }

  required init?(coder: NSCoder) {
    preconditionFailure("create SceneTextField programmatically")
  }

  var activeEditor: NSTextView? {
    leavingFocus ? nil : (currentEditor() as? NSTextView)
  }

  var isComposing: Bool {
    activeEditor?.hasMarkedText() == true
  }

  func applyControlledValue(_ value: String) {
    if isComposing {
      pendingValue = value == lastAuthoredValue ? nil : value
      return
    }
    pendingValue = nil
    guard value != lastAuthoredValue else { return }
    lastAuthoredValue = value
    if let editor = activeEditor {
      if editor.string == value { return }
      let prevSel = editor.selectedRange()
      writingValue = true
      editor.string = value
      let clampedLoc = min(prevSel.location, (value as NSString).length)
      let clampedLen = min(prevSel.length, (value as NSString).length - clampedLoc)
      editor.setSelectedRange(NSRange(location: clampedLoc, length: max(0, clampedLen)))
      writingValue = false
    } else if stringValue != value {
      writingValue = true
      stringValue = value
      writingValue = false
    }
  }

  func applyAlignmentSafely(_ align: NSTextAlignment) {
    if let editor = activeEditor {
      editor.alignment = align
      deferredAlignment = align
    } else if alignment != align {
      alignment = align
    }
  }

  func applyPlaceholder(_ text: String, colour: NSColor?) {
    if !text.isEmpty {
      let resolved: NSColor
      if let colour {
        resolved = colour
      } else if !isBezeled && !isBordered {
        // Unbezeled custom-styled `NSTextField` renders plain `placeholderString` at near-full
        // foreground contrast; supply a muted adaptive placeholder colour matching `SceneTextAreaView`
        // (`Wave 4b B5`).
        let dark = host?.isDarkAppearance ?? macViewIsDark(self)
        resolved =
          dark
          ? NSColor(srgbRed: 0.62, green: 0.65, blue: 0.71, alpha: 0.78)
          : NSColor(srgbRed: 0.45, green: 0.47, blue: 0.52, alpha: 0.78)
      } else {
        if placeholderAttributedString != nil { placeholderAttributedString = nil }
        if placeholderString != text { placeholderString = text }
        return
      }
      let attrs: [NSAttributedString.Key: Any] = [
        .foregroundColor: resolved,
        .font: font ?? NSFont.systemFont(ofSize: NSFont.systemFontSize),
      ]
      let next = NSAttributedString(string: text, attributes: attrs)
      if placeholderAttributedString != next { placeholderAttributedString = next }
    } else {
      if placeholderAttributedString != nil { placeholderAttributedString = nil }
      if placeholderString != "" { placeholderString = "" }
    }
  }

  override func becomeFirstResponder() -> Bool {
    let accepted = super.becomeFirstResponder()
    if accepted { host?.deliverFieldFocus(nodeId: nodeId, focused: true) }
    return accepted
  }

  func controlTextDidBeginEditing(_ obj: Notification) {
    host?.deliverFieldFocus(nodeId: nodeId, focused: true)
  }

  func controlTextDidChange(_ obj: Notification) {
    guard !writingValue else { return }
    if isComposing { return }
    // User committed or typed live text; drop any older deferred controlled value from composition.
    pendingValue = nil
    // For change-only fields the authored value stays at the last commit.
    // Reapplying it during a style refresh must leave the draft alone.
    if !changeOnly {
      let current = activeEditor?.string ?? stringValue
      lastAuthoredValue = current
      host?.deliverFieldText(nodeId: nodeId, value: current)
    }
  }

  func controlTextDidEndEditing(_ obj: Notification) {
    if let editor = currentEditor() as? NSTextView, editor.hasMarkedText() {
      // Discard marked text BEFORE unmarkText to prevent double-commit (`Exact2 Trap 15`).
      writingValue = true
      editor.inputContext?.discardMarkedText()
      if editor.hasMarkedText() { editor.unmarkText() }
      writingValue = false
    }
    leavingFocus = true
    let finalText = stringValue
    leavingFocus = false
    if let pending = pendingValue {
      pendingValue = nil
      applyControlledValue(pending)
    } else if finalText != lastAuthoredValue {
      lastAuthoredValue = finalText
      host?.deliverFieldText(nodeId: nodeId, value: finalText)
    }
    if let align = deferredAlignment {
      deferredAlignment = nil
      DispatchQueue.main.async { [weak self] in
        if let self, self.currentEditor() == nil { self.alignment = align }
      }
    }
    host?.noteFieldBlur(nodeId)
  }

  func control(_ control: NSControl, textView: NSTextView, doCommandBy sel: Selector) -> Bool {
    host?.prepareFieldTraversal(sel, editor: textView)
    if sel == #selector(NSResponder.insertNewline(_:)) {
      if textView.hasMarkedText() { return false }
      host?.deliverFieldSubmit(nodeId: nodeId)
      return true
    }
    return false
  }
}

/// Multiline `textarea` backed by `NSScrollView` + `NSTextView` on TextKit 2 (never overrides
/// `draw(_:)`) with its own per-editor `UndoManager` and explicit `undo:`/`redo:` (`Exact2 Trap 14`).
class SceneTextAreaView: NSTextView {
  func sourceForInsertion(at index: Int) -> (String, Int) { (string, index) }

  var editSource: String {
    get { string }
    set { string = newValue }
  }

  let nodeId: UInt32
  weak var host: SessionView?
  let editorUndo = UndoManager()
  var formatting: (any SceneAreaFormatting)?
  var writingValue = false
  var pendingValue: String?
  var lastAuthoredValue: String = ""
  var changeOnly = false
  private let placeholderField = NSTextField(labelWithString: "")

  /// Construct on macOS 14+ TextKit 2 (`NSTextLayoutManager` + `NSTextContentStorage`, NEVER
  /// touching `.layoutManager` or overriding `draw(_:)`; `Exact2 Trap 12`).
  init(nodeId: UInt32, frame: NSRect) {
    self.nodeId = nodeId
    let textLayoutManager = NSTextLayoutManager()
    let textContentStorage = NSTextContentStorage()
    textContentStorage.addTextLayoutManager(textLayoutManager)
    let container = NSTextContainer(size: NSSize(width: max(1, frame.width), height: 10_000_000))
    container.widthTracksTextView = true
    textLayoutManager.textContainer = container
    super.init(frame: frame, textContainer: container)
    isRichText = false
    allowsUndo = true
    isEditable = true
    isSelectable = true
    drawsBackground = false
    textContainerInset = NSSize(width: 6, height: 6)
    isVerticallyResizable = true
    isHorizontallyResizable = false
    autoresizingMask = [.width]
    placeholderField.setAccessibilityElement(false)
    placeholderField.isEditable = false
    placeholderField.isSelectable = false
    placeholderField.isBordered = false
    placeholderField.drawsBackground = false
    placeholderField.textColor = .placeholderTextColor
    placeholderField.lineBreakMode = .byWordWrapping
    placeholderField.maximumNumberOfLines = 0
    placeholderField.isHidden = true
    addSubview(placeholderField)
  }

  func applyPlaceholder(_ text: String, colour: NSColor?) {
    if placeholderField.stringValue != text { placeholderField.stringValue = text }
    let dark =
      superview != nil ? macViewIsDark(self) : (host?.isDarkAppearance ?? macViewIsDark(self))
    let resolved =
      colour
      ?? (dark
        ? NSColor(srgbRed: 0.62, green: 0.65, blue: 0.71, alpha: 0.85)
        : NSColor(srgbRed: 0.45, green: 0.47, blue: 0.52, alpha: 0.85))
    placeholderField.textColor = resolved
    placeholderField.font = font ?? NSFont.systemFont(ofSize: NSFont.systemFontSize)
    syncPlaceholderVisibility()
  }

  func syncPlaceholderVisibility() {
    let show = string.isEmpty && !placeholderField.stringValue.isEmpty
    if placeholderField.isHidden != !show { placeholderField.isHidden = !show }
    if show {
      let padX = textContainerInset.width + (textContainer?.lineFragmentPadding ?? 5)
      let padY = textContainerInset.height
      // Use enclosing clip view width when `NSTextView` itself hasn't grown yet so placeholder
      // text never collapses to 20pt wide during first-frame or empty-state transitions (`Wave 2 B4`).
      let hostW = enclosingScrollView?.contentView.bounds.width ?? bounds.width
      let hostH = enclosingScrollView?.contentView.bounds.height ?? bounds.height
      let availW = max(40, max(bounds.width, hostW) - padX * 2)
      let availH = max(24, max(bounds.height, hostH) - padY * 2)
      placeholderField.frame = NSRect(x: padX, y: padY, width: availW, height: availH)
    }
  }

  override func layout() {
    super.layout()
    syncPlaceholderVisibility()
  }

  required init?(coder: NSCoder) {
    preconditionFailure("create SceneTextAreaView programmatically")
  }

  override var undoManager: UndoManager? { editorUndo }

  private var acceptsHistory: Bool { isEditable && !hasMarkedText() && !writingValue }

  override func performKeyEquivalent(with event: NSEvent) -> Bool {
    let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
    guard modifiers == .command || modifiers == [.command, .shift] else {
      return super.performKeyEquivalent(with: event)
    }
    let history = event.charactersIgnoringModifiers?.lowercased() == "z"
    if !history && formatting == nil { return super.performKeyEquivalent(with: event) }
    // A window can ask every child about a key equivalent. Only the focused editor may consume it.
    guard let window, window.firstResponder === self,
      NSApp.keyWindow == nil || NSApp.keyWindow === window,
      event.window == nil || event.window === window, acceptsHistory
    else { return false }
    if !history {
      if formatting?.handle(event) == true { return true }
      return super.performKeyEquivalent(with: event)
    }
    if modifiers.contains(.shift) {
      guard editorUndo.canRedo else { return false }
      redo(nil)
    } else {
      guard editorUndo.canUndo else { return false }
      undo(nil)
    }
    return true
  }

  override func keyDown(with event: NSEvent) {
    let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
    if event.keyCode == 48 && (modifiers == .control || modifiers == [.control, .shift]) {
      if modifiers.contains(.shift) {
        window?.selectKeyView(preceding: self)
      } else {
        window?.selectKeyView(following: self)
      }
      return
    }
    super.keyDown(with: event)
  }

  private func applyHistory(_ apply: () -> Void) {
    // TextKit can mutate the storage without calling didChangeText. Publish once either way.
    writingValue = true
    apply()
    writingValue = false
    syncPlaceholderVisibility()
    publishEdit()
  }

  @objc func undo(_ sender: Any?) {
    if acceptsHistory && editorUndo.canUndo { applyHistory(editorUndo.undo) }
  }

  @objc func redo(_ sender: Any?) {
    if acceptsHistory && editorUndo.canRedo { applyHistory(editorUndo.redo) }
  }

  override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
    if item.action == #selector(undo(_:)) { return acceptsHistory && editorUndo.canUndo }
    if item.action == #selector(redo(_:)) { return acceptsHistory && editorUndo.canRedo }
    return super.validateUserInterfaceItem(item)
  }

  func applyControlledValue(_ value: String) {
    if hasMarkedText() {
      pendingValue = value == lastAuthoredValue ? nil : value
      return
    }
    pendingValue = nil
    guard value != lastAuthoredValue else { return }
    lastAuthoredValue = value
    if editSource == value {
      syncPlaceholderVisibility()
      return
    }
    let prev = selectedRange()
    // A reused editor can now represent a different note. A normal edit echo returned above.
    breakUndoCoalescing()
    editorUndo.removeAllActions()
    writingValue = true
    editSource = value
    let len = string.utf16.count
    let loc = min(prev.location, len)
    setSelectedRange(NSRange(location: loc, length: min(prev.length, len - loc)))
    writingValue = false
    syncPlaceholderVisibility()
    formatting?.refresh()
  }

  override func didChangeText() {
    super.didChangeText()
    syncPlaceholderVisibility()
    guard !writingValue, !hasMarkedText() else { return }
    publishEdit()
  }

  private func publishEdit() {
    formatting?.refresh()
    pendingValue = nil
    if !changeOnly {
      lastAuthoredValue = editSource
      host?.deliverFieldText(nodeId: nodeId, value: lastAuthoredValue)
    }
  }

  override func becomeFirstResponder() -> Bool {
    let ok = super.becomeFirstResponder()
    if ok {
      formatting?.refresh()
      host?.deliverFieldFocus(nodeId: nodeId, focused: true)
    }
    return ok
  }

  override func resignFirstResponder() -> Bool {
    if hasMarkedText() {
      writingValue = true
      inputContext?.discardMarkedText()
      if hasMarkedText() { unmarkText() }
      writingValue = false
    }
    let ok = super.resignFirstResponder()
    if ok {
      formatting?.refresh()
      if let pending = pendingValue {
        pendingValue = nil
        applyControlledValue(pending)
      } else if changeOnly && editSource != lastAuthoredValue {
        lastAuthoredValue = editSource
        host?.deliverFieldText(nodeId: nodeId, value: lastAuthoredValue)
      }
      host?.noteFieldBlur(nodeId)
    }
    return ok
  }
}

@MainActor protocol SceneAreaFormatting: NSTextViewDelegate {
  func refresh()
  func handle(_ event: NSEvent) -> Bool
}

final class SceneTextAreaScroll: NSScrollView {
  let textArea: SceneTextAreaView
  var writingSettings: MacWritingSettings? {
    didSet { writingSettings?.apply(to: textArea, replacing: oldValue) }
  }

  init(nodeId: UInt32, frame: NSRect = .zero) {
    self.textArea = MacAreaView(nodeId: nodeId, frame: frame)
    super.init(frame: frame)
    wantsLayer = true
    drawsBackground = true
    backgroundColor = .textBackgroundColor
    borderType = .bezelBorder
    hasVerticalScroller = true
    autohidesScrollers = true
    documentView = textArea
  }

  required init?(coder: NSCoder) {
    preconditionFailure("create SceneTextAreaScroll programmatically")
  }

  override func layout() {
    super.layout()
    let clipSize = contentView.bounds.size
    if clipSize.width > 0 && clipSize.height > 0 {
      textArea.minSize = NSSize(width: 0, height: clipSize.height)
    }
    if clipSize.width > 0
      && (textArea.frame.width != clipSize.width || textArea.frame.height < clipSize.height)
    {
      textArea.setFrameSize(
        NSSize(width: clipSize.width, height: max(clipSize.height, textArea.frame.height)))
    }
    textArea.syncPlaceholderVisibility()
  }
}

final class SceneSecureTextField: NSSecureTextField, NSTextFieldDelegate {
  let nodeId: UInt32
  weak var host: SessionView?
  var writingValue = false
  var lastAuthoredValue: String = ""
  var changeOnly = false

  init(nodeId: UInt32, frame: NSRect = .zero) {
    self.nodeId = nodeId
    super.init(frame: frame)
    isEditable = true
    isSelectable = true
    isBezeled = true
    bezelStyle = .roundedBezel
    drawsBackground = true
    usesSingleLineMode = true
    delegate = self
  }

  required init?(coder: NSCoder) {
    preconditionFailure("create SceneSecureTextField programmatically")
  }

  func applyControlledValue(_ value: String) {
    guard value != lastAuthoredValue else { return }
    lastAuthoredValue = value
    if stringValue != value {
      writingValue = true
      stringValue = value
      writingValue = false
    }
  }

  func applyPlaceholder(_ text: String, colour: NSColor?) {
    if !text.isEmpty {
      let resolved: NSColor
      if let colour {
        resolved = colour
      } else if !isBezeled && !isBordered {
        // Unbezeled custom-styled `NSTextField` renders plain `placeholderString` at near-full
        // foreground contrast; supply a muted adaptive placeholder colour matching `SceneTextAreaView`
        // (`Wave 4b B5`).
        let dark = host?.isDarkAppearance ?? macViewIsDark(self)
        resolved =
          dark
          ? NSColor(srgbRed: 0.62, green: 0.65, blue: 0.71, alpha: 0.78)
          : NSColor(srgbRed: 0.45, green: 0.47, blue: 0.52, alpha: 0.78)
      } else {
        if placeholderAttributedString != nil { placeholderAttributedString = nil }
        if placeholderString != text { placeholderString = text }
        return
      }
      let attrs: [NSAttributedString.Key: Any] = [
        .foregroundColor: resolved,
        .font: font ?? NSFont.systemFont(ofSize: NSFont.systemFontSize),
      ]
      let next = NSAttributedString(string: text, attributes: attrs)
      if placeholderAttributedString != next { placeholderAttributedString = next }
    } else {
      if placeholderAttributedString != nil { placeholderAttributedString = nil }
      if placeholderString != "" { placeholderString = "" }
    }
  }

  override func becomeFirstResponder() -> Bool {
    let accepted = super.becomeFirstResponder()
    if accepted { host?.deliverFieldFocus(nodeId: nodeId, focused: true) }
    return accepted
  }

  func controlTextDidBeginEditing(_ obj: Notification) {
    host?.deliverFieldFocus(nodeId: nodeId, focused: true)
  }

  func controlTextDidChange(_ obj: Notification) {
    guard !writingValue else { return }
    if !changeOnly {
      let current = currentEditor()?.string ?? stringValue
      lastAuthoredValue = current
      host?.deliverFieldText(nodeId: nodeId, value: current)
    }
  }

  func controlTextDidEndEditing(_ obj: Notification) {
    let finalText = stringValue
    if changeOnly && finalText != lastAuthoredValue {
      lastAuthoredValue = finalText
      host?.deliverFieldText(nodeId: nodeId, value: finalText)
    }
    host?.noteFieldBlur(nodeId)
  }

  func control(_ control: NSControl, textView: NSTextView, doCommandBy sel: Selector) -> Bool {
    host?.prepareFieldTraversal(sel, editor: textView)
    if sel == #selector(NSResponder.insertNewline(_:)) {
      if textView.hasMarkedText() { return false }
      host?.deliverFieldSubmit(nodeId: nodeId)
      return true
    }
    return false
  }
}

@MainActor protocol MacDraftEditor: AnyObject {
  var changeOnly: Bool { get }
  func commitDraft(to host: SessionView, id: UInt32) -> Bool
}

@MainActor private protocol MacTextDraft: MacDraftEditor {
  var lastAuthoredValue: String { get set }
  var draftText: String { get }
}

extension MacTextDraft {
  func commitDraft(to host: SessionView, id: UInt32) -> Bool {
    let value = draftText
    let previous = lastAuthoredValue
    guard value != previous else { return true }
    lastAuthoredValue = value
    if host.deliverFieldText(nodeId: id, value: value) { return true }
    lastAuthoredValue = previous
    return false
  }
}

extension SceneTextField: MacTextDraft {
  fileprivate var draftText: String { activeEditor?.string ?? stringValue }
}

extension SceneSecureTextField: MacTextDraft {
  fileprivate var draftText: String { currentEditor()?.string ?? stringValue }
}

extension SceneTextAreaView: MacTextDraft {
  fileprivate var draftText: String { editSource }
}

extension SessionView {
  // AppKit tests nextValidKeyView before it asks the window to move focus.
  func prepareFieldTraversal(_ command: Selector, editor: NSTextView) {
    guard
      command == #selector(NSResponder.insertTab(_:))
        || command == #selector(NSResponder.insertBacktab(_:)), !editor.hasMarkedText()
    else { return }
    rebuildKeyViewLoopIfNeeded()
  }

  func deliverFieldFocus(nodeId: UInt32, focused: Bool) {
    if focused { flushPendingFocusOut() }
    deliverMacNodeFocus(nodeId, focused: focused)
  }

  @discardableResult
  func deliverFieldText(nodeId: UInt32, value: String) -> Bool {
    flushPendingFocusOut()
    guard let session, let snapshot, let node = snapshot.node(nodeId), !snapshot.inert(nodeId),
      node.flags & SceneFlag.disabled == 0
    else { return false }
    let target = ExactSceneTarget(
      revision: snapshot.header.revision, node: nodeId, generation: node.generation)
    guard postAppText(session, target, value, snapshot) else { return false }
    take()
    return true
  }

  // A submit or a workspace close can arrive while AppKit still owns the draft.
  func commitActiveFieldDraft(for target: UInt32? = nil) -> Bool {
    guard !macWorkspaceComposing(self) else { return false }
    guard let id = activeFocusedMacNodeId(), target == nil || target == id, let view = views[id],
      let editor = ((view as? SceneTextAreaScroll)?.textArea ?? view) as? MacDraftEditor,
      editor.changeOnly
    else { return true }
    return editor.commitDraft(to: self, id: id)
  }

  func deliverFieldSubmit(nodeId: UInt32) {
    flushPendingFocusOut()
    // Committing can replace the field. Only submit to the original generation.
    guard let generation = snapshot?.node(nodeId)?.generation,
      commitActiveFieldDraft(for: nodeId),
      let session, let snapshot, let node = snapshot.node(nodeId), node.generation == generation,
      !snapshot.inert(nodeId), node.flags & SceneFlag.disabled == 0
    else { return }
    let target = ExactSceneTarget(
      revision: snapshot.header.revision, node: nodeId, generation: node.generation)
    if postAppFieldSubmit(session, target, snapshot) {
      take()
    }
  }

  func noteFieldBlur(_ nodeId: UInt32) {
    guard fieldFocus?.node == nodeId, fieldFocus?.ending == false else { return }
    fieldFocus?.ending = true
    // AppKit can end editing inside a responder change. A subsequent input
    // flushes this first. Without another input, blur still needs a turn.
    DispatchQueue.main.async { [weak self] in self?.flushPendingFocusOut() }
  }
}

/// AppKit installs one shared NSTextView while editing single-line fields. The first
/// responder covers both that editor and a multiline field without scanning any views.
func macWorkspaceComposing(_ host: SessionView) -> Bool {
  (macInputWindow(host)?.firstResponder as? NSTextView)?.hasMarkedText() == true
}
