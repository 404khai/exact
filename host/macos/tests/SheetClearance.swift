import AppKit

// The engine can publish the new credit after AppKit has laid out the changed
// safe area. Check the row on both sides of that boundary, including a stale
// refresh of the previously published clearance.
MainActor.assumeIsolated {
  let rect = NSMakeRect(0, 0, 412, 301)
  let sheet = NSWindow(contentRect: rect, styleMask: [.titled], backing: .buffered, defer: false)
  let pane = NSView(frame: rect)
  sheet.contentView = pane
  let list = SceneScrollView(nodeId: 1, frame: pane.bounds)
  pane.addSubview(list)
  list.updateExtent(CGSize(width: 1200, height: 1200))
  let padding = NSEdgeInsets(top: 96, left: 60, bottom: 0, right: 0)
  func bind(_ inset: NSEdgeInsets, reads: Bool) {
    list.setNavigationInsets(
      primary: true, creditLimit: inset, padding: padding, readsInset: reads)
    pane.layoutSubtreeIfNeeded()
  }
  let zero = NSEdgeInsets()
  bind(zero, reads: false)
  precondition(list.automaticallyAdjustsContentInsets)
  bind(zero, reads: true)
  precondition(!list.automaticallyAdjustsContentInsets)
  let origin = NSPoint(x: 180, y: 160)
  list.contentView.scroll(to: origin)
  let point = NSPoint(x: 230, y: 220)
  let anchor = list.flippedDoc.convert(point, to: nil)
  var previous = zero
  for depth: CGFloat in [18, 46, 12, 0, 18, 0] {
    let next = NSEdgeInsets(top: depth, left: depth / 2, bottom: 0, right: 0)
    pane.additionalSafeAreaInsets = next
    pane.layoutSubtreeIfNeeded()
    precondition(NSEdgeInsetsEqual(list.safeAreaInsets, next))
    precondition(list.flippedDoc.convert(point, to: nil) == anchor)
    bind(previous, reads: true)
    precondition(list.contentView.bounds.origin == origin)
    bind(next, reads: true)
    precondition(list.flippedDoc.convert(point, to: nil) == anchor)
    precondition(NSEdgeInsetsEqual(list.contentInsets, zero))
    precondition(NSEdgeInsetsEqual(list.scrollerInsets, next))
    previous = next
  }
  bind(zero, reads: false)
  precondition(list.automaticallyAdjustsContentInsets)
}
