private final class StripScroll: UIScrollView {
  var horizontalMoves: [CGFloat] = []
  override var contentOffset: CGPoint {
    didSet {
      if contentOffset.x != oldValue.x { horizontalMoves.append(contentOffset.x) }
    }
  }
  var simulateDrag = false
  override var isDragging: Bool { simulateDrag || super.isDragging }
}

extension FoldHostProbeMain {
  static func nestedStrip(_ parent: UIScrollView, controller: UIViewController) {
    let host = SessionView(frame: parent.bounds)
    host.snapshot?.header.revision = 9
    let width = parent.bounds.width
    let strip = StripScroll(frame: CGRect(x: 0, y: parent.bounds.minY, width: width, height: 48))
    parent.addSubview(strip)
    defer { strip.removeFromSuperview() }
    strip.contentSize = CGSize(width: width + 256, height: 48)
    host.views[11] = strip
    host.locateScrollInset(11, under: parent)
    let parentInset = parent.adjustedContentInset
    let band = parent.safeAreaInsets.right
    check(band >= 84 && parentInset.right == 0, "expected an unpaid right band")
    func sample(_ cover: Bool, _ right: CGFloat, _ reason: String) {
      host.applyScrollInsets(cover: cover, barChanges: [])
      strip.layoutIfNeeded()
      check(
        strip.adjustedContentInset.right == right,
        "\(reason): expected \(right), got \(strip.adjustedContentInset.right)")
      check(
        strip.contentInsetAdjustmentBehavior == (cover ? .never : .automatic),
        "\(reason): unexpected adjustment policy")
      check(parent.adjustedContentInset == parentInset, "nested strip changed its parent")
      check(
        strip.adjustedContentInset.top == 0 && strip.adjustedContentInset.bottom == 0,
        "the strip consumed a vertical inset")
      check(
        strip.contentInset == .zero && strip.verticalScrollIndicatorInsets == .zero,
        "the host wrote an extra inset")
      check(
        strip.automaticallyAdjustsScrollIndicatorInsets
          && strip.horizontalScrollIndicatorInsets == .zero,
        "nested strip changed the native indicator")
    }
    sample(false, band, "mounted strip")
    strip.frame.size.width = width - band
    sample(false, 0, "inside the safe area")
    strip.frame.size.width = width
    sample(false, band, "full width again")
    strip.setContentOffset(CGPoint(x: 90, y: 0), animated: false)
    sample(true, 0, "cover")
    sample(false, band, "return from cover")
    check(strip.contentOffset.x == 90, "returning to automatic adjustment moved the reader")
    strip.contentSize.width = width
    sample(false, 0, "exact fit")
    strip.contentSize.width += 256
    sample(false, band, "late overflow")
    strip.setContentOffset(CGPoint(x: 256 + band, y: 0), animated: false)
    sample(true, 0, "end to cover")
    check(strip.contentOffset.x == 256, "cover did not keep the last card visible")
    sample(false, band, "end from cover")
    check(strip.contentOffset.x == 256 + band, "the last card moved under the right band on return")
    host.terms.overlap.right = Float(band)
    host.applyScrollInsets(cover: true, barChanges: [])
    strip.layoutIfNeeded()
    check(
      strip.adjustedContentInset.right == band && strip.contentOffset.x == 256 + band,
      "cover lost the reported end clearance")
    strip.horizontalMoves.removeAll()
    sample(false, band, "return with reported clearance")
    check(
      strip.horizontalMoves.isEmpty,
      "reported clearance moved the reader through \(strip.horizontalMoves)")
    check(strip.contentOffset.x == 256 + band, "the same clearance was applied twice")
    strip.contentSize.width = width
    host.applyScrollInsets(cover: false, barChanges: [])
    strip.layoutIfNeeded()
    check(strip.adjustedContentInset.right == band, "exact fit lost reported clearance")
    strip.contentSize.width += 256
    sample(false, band, "overflow with reported clearance")
    host.terms.overlap.right = 0
    host.applyScrollInsets(cover: true, barChanges: [])
    strip.setContentOffset(CGPoint(x: 256, y: 0), animated: false)
    strip.simulateDrag = true
    sample(false, band, "return during a drag")
    check(strip.contentOffset.x == 256, "release of the safe area moved a live drag")
    strip.simulateDrag = false
    host.retireScrollInset(11, strip, keepingDisplay: false)
    host.views[12] = host.views.removeValue(forKey: 11)
    host.reportsTerms = false
    host.locateScrollInset(12, under: parent)
    sample(false, band, "reused without scroll reports")
    sample(true, 0, "cover before growth")
    strip.setContentOffset(CGPoint(x: 256, y: 0), animated: false)
    let previous = ViewportScrollInsets.Position(strip)
    strip.contentSize.width += 44
    host.applyScrollInsets(cover: false, barChanges: [], positions: [12: previous])
    strip.layoutIfNeeded()
    check(strip.contentOffset.x == 300 + band, "simultaneous growth lost the last card")
    sample(true, 0, "cover before shrink")
    strip.setContentOffset(CGPoint(x: 200, y: 0), animated: false)
    let interior = ViewportScrollInsets.Position(strip)
    strip.contentSize.width = width + 40
    strip.horizontalMoves.removeAll()
    host.applyScrollInsets(cover: false, barChanges: [], positions: [12: interior])
    strip.layoutIfNeeded()
    check(
      strip.contentOffset.x == 40 + band && strip.horizontalMoves.allSatisfy { $0 <= 40 + band },
      "shrink wrote beyond the new end: \(strip.horizontalMoves)")
    strip.contentSize.width = width + 300
    let old = controller.additionalSafeAreaInsets
    defer {
      controller.additionalSafeAreaInsets = old
      parent.window?.layoutIfNeeded()
    }
    controller.additionalSafeAreaInsets.left = 44
    parent.window?.layoutIfNeeded()
    strip.layoutIfNeeded()
    let left = strip.safeAreaInsets.left
    check(left >= 44 && strip.adjustedContentInset.left == left, "missing leading clearance")
    host.applyScrollInsets(cover: true, barChanges: [])
    strip.setContentOffset(CGPoint(x: 90, y: 0), animated: false)
    host.applyScrollInsets(cover: false, barChanges: [])
    strip.layoutIfNeeded()
    check(
      strip.adjustedContentInset.left == left && strip.contentOffset.x + left == 90,
      "return moved the reading position relative to the leading edge")
    host.reportsTerms = true
    host.terms.overlap.right = Float(band)
    host.applyScrollInsets(cover: true, barChanges: [])
    strip.setContentOffset(CGPoint(x: 90, y: 0), animated: false)
    strip.horizontalMoves.removeAll()
    sample(false, band, "both edges change")
    check(
      strip.horizontalMoves == [90 - left],
      "the reported right edge disturbed the leading origin: \(strip.horizontalMoves)")
  }
}
