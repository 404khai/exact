import UIKit

// Use the attributed string the label shows, including the authored fixed
// line height, tab stops and run fonts. Coordinates are local to the label.
@MainActor
final class SelectionLayout {
  let storage: NSTextStorage
  let layout = NSLayoutManager()
  let container: NSTextContainer
  let offset: CGPoint

  init(_ label: UILabel, _ source: NSAttributedString) {
    storage = NSTextStorage(attributedString: source)
    let area = label.textRect(forBounds: label.bounds, limitedToNumberOfLines: label.numberOfLines)
    offset = CGPoint(x: 0, y: area.minY)
    container = NSTextContainer(
      size: CGSize(width: label.bounds.width, height: .greatestFiniteMagnitude))
    // Let labels with custom wrapping apply the same break decisions to
    // selection without inserting layout-only characters in the document.
    layout.delegate = label as? NSLayoutManagerDelegate
    container.lineFragmentPadding = 0
    container.maximumNumberOfLines = label.numberOfLines
    container.lineBreakMode = label.lineBreakMode
    layout.addTextContainer(container)
    storage.addLayoutManager(layout)
    layout.ensureLayout(for: container)
  }

  func index(_ point: CGPoint) -> Int {
    var fraction: CGFloat = 0
    let position = layout.characterIndex(
      for: CGPoint(x: point.x - offset.x, y: point.y - offset.y),
      in: container, fractionOfDistanceBetweenInsertionPoints: &fraction)
    guard position < storage.length else { return storage.length }
    let cluster = (storage.string as NSString).rangeOfComposedCharacterSequence(at: position)
    return fraction > 0.5 ? NSMaxRange(cluster) : cluster.location
  }

  func direction(_ position: Int) -> NSWritingDirection {
    guard storage.length > 0 else { return .natural }
    let glyph = layout.glyphIndexForCharacter(at: min(position, storage.length - 1))
    var level: UInt8 = 0
    _ = layout.getGlyphs(
      in: NSRange(location: glyph, length: 1), glyphs: nil,
      properties: nil, characterIndexes: nil, bidiLevels: &level)
    return level & 1 == 0 ? .leftToRight : .rightToLeft
  }

  func rectangles(_ range: NSRange, firstIn clip: CGRect? = nil) -> [CGRect] {
    let glyphs = layout.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
    var pieces: [CGRect] = []
    // A newline fills the remaining width of a TextKit selection rectangle.
    // Bound each visual run by its own line's occupied width and type metrics.
    layout.enumerateLineFragments(forGlyphRange: glyphs) { line, used, _, row, stop in
      let cut = NSIntersectionRange(row, glyphs)
      guard cut.length > 0, used.width > 0 else { return }
      let index = self.layout.characterIndexForGlyph(at: cut.location)
      guard index < self.storage.length else { return }
      let font = self.storage.attribute(.font, at: index, effectiveRange: nil) as? UIFont
      let baseline = line.minY + self.layout.location(forGlyphAt: cut.location).y
      self.layout.enumerateEnclosingRects(
        forGlyphRange: cut,
        withinSelectedGlyphRange: NSRange(location: NSNotFound, length: 0), in: self.container
      ) { rect, done in
        var fragment = rect.intersection(used)
        guard !fragment.isEmpty else { return }
        if let font {
          fragment.origin.y = baseline - font.ascender
          fragment.size.height = font.ascender - font.descender
        }
        let local = fragment.offsetBy(dx: self.offset.x, dy: self.offset.y)
        let box = clip.map { $0.intersection(local) } ?? local
        if box.isEmpty { return }
        pieces.append(box)
        if clip != nil { done.pointee = true }
      }
      if clip != nil && !pieces.isEmpty { stop.pointee = true }
    }
    return pieces
  }

  func caret(_ position: Int) -> CGRect {
    guard storage.length > 0 else { return .zero }
    let atEnd = position == storage.length
    let index = atEnd ? position - 1 : position
    let cluster = (storage.string as NSString).rangeOfComposedCharacterSequence(at: index)
    guard let rect = rectangles(cluster).first else { return .zero }
    let right = atEnd != (direction(index) == .rightToLeft)
    return CGRect(x: right ? rect.maxX : rect.minX, y: rect.minY, width: 1, height: rect.height)
  }
}
