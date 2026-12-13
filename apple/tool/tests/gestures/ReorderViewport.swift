// A standalone process has no UIKit touch dispatcher to drive transitions.
@MainActor final class ProbeGrip: ReorderGrip {
  private var observed: UIGestureRecognizer.State = .possible
  override var state: UIGestureRecognizer.State {
    get { observed }
    set { observed = newValue }
  }
}

@MainActor final class ResetProbe: ReorderGrip {
  let handleNode: UInt64 = 42
  var hostSession: ResetHost!

  // Recognizer reset implementation
}

@MainActor final class ResetHost {
  var reorderContact = ReorderContact()
  var raw: ResetHost? { self }
  var sample: (() -> Bool)!
  var cancelled = false

  func refreshReorder(now: Double, inputHandle: UInt64) -> Bool {
    precondition(reorderContact.allowsAction && inputHandle == 42)
    return sample()
  }
}

@MainActor func exact_gesture_reorder_cancel(_ host: ResetHost, _ now: Double) {
  host.cancelled = true
}

@main struct Probe {
  @MainActor static func main() {
    let root = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: 840))
    let parent = UIScrollView(frame: CGRect(x: 10, y: 30, width: 360, height: 500))
    parent.contentSize = CGSize(width: 360, height: 1200)
    root.addSubview(parent)
    let list = UIScrollView(frame: CGRect(x: 12, y: 110, width: 320, height: 240))
    parent.addSubview(list)
    list.contentInsetAdjustmentBehavior = .never
    list.contentSize = CGSize(width: 320, height: 600)
    let row = UIView(frame: CGRect(x: 0, y: 90, width: 320, height: 44))
    list.addSubview(row)
    var g = [Double](repeating: 0, count: 8)
    for (top, bottom, y) in [(60.0, 34.0, -60.0), (24, 0, 65.5), (0, 0, 80), (24, 10, -32)] {
      list.contentInset = UIEdgeInsets(top: top, left: 0, bottom: bottom, right: 0)
      list.contentOffset.y = y
      parent.contentOffset.y += 17
      precondition(reorderViewport(list, in: root, &g))
      let predicted = g[1] + row.frame.minY - g[4]
      let actual = row.convert(row.bounds, to: root).minY
      precondition(abs(predicted - actual) < 0.01, "lifted row \(predicted), UIKit \(actual)")
      precondition(g[1] == list.convert(list.bounds, to: root).minY + top)
      precondition(g[3] == 240 - top - bottom && g[5] == 360 + top + bottom)
    }
    list.contentInset.left = 44
    list.contentOffset.x = -44
    precondition(reorderViewport(list, in: root, &g))
    let edge = list.convert(list.bounds, to: root).maxX
    precondition(g[0] + g[2] <= edge, "left inset moved hit testing into the adjacent list")
    let actualRow = row.convert(row.bounds, to: root)
    precondition(g[2] == 276)
    precondition(reorderLiftRect(row.layer, in: root, &g))
    precondition(
      g[2] == actualRow.width && g[0] + g[2] * 0.5 == actualRow.midX, "hit interval clipped lift")
    list.contentOffset.x = 0
    precondition(reorderViewport(list, in: root, &g))
    precondition(g[7] == row.convert(row.bounds, to: root).minX && g[0] == g[7] + 44)
    for covered in [false, true] {
      let grip = ResetProbe(target: nil, action: nil)
      let host = ResetHost()
      grip.hostSession = host
      grip.activeTouch = UITouch()
      precondition(host.reorderContact.pointer(for: grip, begin: true) != nil)
      var sampled = false
      host.sample = {
        sampled = true
        precondition(reorderViewport(list, in: root, &g))
        precondition(
          abs(g[1] + row.frame.minY - g[4] - row.convert(row.bounds, to: root).minY) < 0.01)
        return g[3] > 0
      }
      parent.contentOffset.y += 23
      if covered { list.contentInset.bottom = list.bounds.height }
      grip.reset()
      precondition(sampled, "reset skipped the last viewport sample")
      precondition(host.cancelled != covered, "reset cancelled a second time")
      precondition(grip.activeTouch == nil && host.reorderContact.allowsAction)
    }
    let first = ProbeGrip(target: nil, action: nil)
    let second = ProbeGrip(target: nil, action: nil)
    var contact = ReorderContact()
    let pointer = contact.pointer(for: first, begin: true)
    precondition(pointer != nil && !contact.allowsAction)
    first.state = .began
    first.state = .changed
    contact.retireIfLost(true)?.interruptReorder()
    precondition(first.state == .changed)
    precondition(contact.pointer(for: second, begin: true) == nil, "second grip stole contact")
    precondition(contact.pointer(for: second, begin: false) == nil)
    precondition(!contact.release(second))
    precondition(contact.pointer(for: first, begin: false) == pointer)
    contact.retireIfLost(false)?.interruptReorder()
    precondition(first.state == .cancelled, "lost viewport did not cancel the drag")
    precondition(!contact.release(first))
    precondition(contact.allowsAction)
    let next = contact.pointer(for: second, begin: true)
    precondition(next != nil && next != pointer)
    contact.retireIfLost(false)?.interruptReorder()
    precondition(second.state == .failed && contact.allowsAction)
    var scrolling: UInt32?
    precondition(finishedReorderScroll(&scrolling, next: 10) == nil)
    precondition(finishedReorderScroll(&scrolling, next: 10) == nil)
    precondition(finishedReorderScroll(&scrolling, next: 11) == 10, "lost final scroll on handoff")
    precondition(finishedReorderScroll(&scrolling, next: nil) == 11)
    precondition(finishedReorderScroll(&scrolling, next: nil) == nil)
    let handle = UIView()
    let inner = UIScrollView(frame: CGRect(x: 0, y: 0, width: 160, height: 100))
    handle.addSubview(inner)
    var down = CGPoint(x: 0, y: 30)
    precondition(sheetCanBegin(down, at: handle, within: handle))
    inner.contentSize = CGSize(width: 160, height: 92)
    inner.contentInset = UIEdgeInsets(top: 20, left: 0, bottom: 8, right: 0)
    inner.contentOffset.y = -20
    precondition(gestureScrollAxes(inner) == 2, "both adjusted insets contribute to travel")
    precondition(sheetScroll(at: inner, within: handle) === inner)
    precondition(sheetScroll(at: inner, within: inner) === inner)
    precondition(sheetCanBegin(down, at: inner, within: handle))
    let outer = UIScrollView(frame: inner.frame)
    outer.contentSize = CGSize(width: 160, height: 300)
    outer.contentInset.top = 12
    handle.addSubview(outer)
    outer.addSubview(inner)
    let cell = UIView()
    inner.addSubview(cell)
    outer.contentOffset.y = 10
    precondition(
      !sheetCanBegin(down, at: cell, within: handle),
      "the outer list still has content above the first inner row")
    precondition(
      sheetCanBegin(down, at: cell, within: inner), "lists outside the handle do not own its pull")
    outer.contentOffset.y = -12
    precondition(sheetCanBegin(down, at: cell, within: handle))
    inner.contentOffset.y = 5
    precondition(!sheetCanBegin(down, at: cell, within: handle))
    inner.isScrollEnabled = false
    precondition(sheetCanBegin(down, at: cell, within: handle))
    inner.isScrollEnabled = true
    outer.removeFromSuperview()
    precondition(
      !sheetCanBegin(down, at: cell, within: handle), "the touched row has left the handle")
    handle.addSubview(inner)
    inner.contentOffset.y = -9
    precondition(!sheetCanBegin(down, at: inner, within: handle), "a scrolled list owns the pan")
    inner.contentOffset.y = -20
    down.y = -30
    precondition(
      !sheetCanBegin(down, at: inner, within: handle),
      "an upward drag at the top belongs to the list")
    inner.isScrollEnabled = false
    precondition(sheetScroll(at: inner, within: handle) == nil)
    // A shrinking bottom sheet follows the pull. The opposite edge survives
    // intermediate samples and a cancellation restoring the original height.
    for bottom in [true, false] {
      let box = CALayer()
      root.layer.addSublayer(box)
      box.frame = CGRect(x: 12, y: 80, width: 160, height: 240)
      box.anchorPoint = CGPoint(x: 0.4, y: 0.25)
      box.setAffineTransform(CGAffineTransform(rotationAngle: .pi / 6))
      let initial = box.position
      func corner() -> CGPoint {
        box.convert(
          CGPoint(x: box.bounds.minX, y: bottom ? box.bounds.maxY : box.bounds.minY),
          to: root.layer)
      }
      let fixed = corner()
      for height: CGFloat in [200, 180, 240] {
        resizeHeightDrag(box, to: height, pinnedBottom: bottom)
        precondition(box.bounds.height == height)
        let current = corner()
        precondition(
          hypot(current.x - fixed.x, current.y - fixed.y) < 0.001,
          "the drag must preserve the layout anchor")
      }
      precondition(hypot(box.position.x - initial.x, box.position.y - initial.y) < 0.001)
    }
    print("reorder geometry passed")
  }
}
