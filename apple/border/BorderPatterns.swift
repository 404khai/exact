import UIKit

// Fit whole runs around a closed outline or finish both ends of a straight edge in ink.
private func intervals(_ length: CGFloat, _ width: CGFloat, dotted: Bool, closed: Bool)
  -> [NSNumber]?
{
  let round = dotted && width > 3
  var dash = dotted ? width : width * (width >= 3 ? 2 : 3)
  var gap = dotted ? width : width * (width >= 3 ? 1 : 2)
  let minimum = 2 * dash + (closed ? 2 : 1) * gap
  if !round && length <= 2 * dash { return nil }
  if !round && length <= minimum {
    dash *= length / minimum
    gap *= length / minimum
  } else if !dotted || round {
    let count = max(1, floor((length + (closed ? 0 : gap)) / (dash + gap)))
    func space(_ n: CGFloat) -> CGFloat {
      (length - n * dash) / max(1, closed ? n : n - 1)
    }
    let (a, b) = (space(count), space(count + 1))
    gap = b <= 0 || abs(a - gap) < abs(b - gap) ? a : b
    if round {
      // Each cap extends half a width past the stroke.
      dash = 0.01
      gap += width - dash
    }
  }
  return gap > 0 ? [NSNumber(value: Double(dash)), NSNumber(value: Double(max(0.01, gap)))] : nil
}

private func midline(_ p: ExactScenePaint, _ size: CGSize, _ widths: [CGFloat], _ radii: Radii)
  -> (path: CGPath, length: CGFloat, joins: [(outer: CGPoint, inner: CGPoint)])?
{
  guard radii.contains(where: { $0.0 > 0 && $0.1 > 0 }) else { return nil }
  let (w, h) = (size.width, size.height)
  let (dx, dy) = (widths[1] + widths[3], widths[0] + widths[2])
  let mid = CGRect(
    x: widths[3] / 2, y: widths[0] / 2, width: max(0, w - dx / 2), height: max(0, h - dy / 2))
  let scale = radiusScale(radii, w, h)
  let inner = insetRadii(radii, p, scale)
  let (insideW, insideH) = (max(0, w - dx), max(0, h - dy))
  let fit = radiusScale(inner, insideW, insideH)
  let corners = radii.indices.map { i -> (CGFloat, CGFloat) in
    ((radii[i].0 * scale + inner[i].0 * fit) / 2, (radii[i].1 * scale + inner[i].1 * fit) / 2)
  }
  let midFit = radiusScale(corners, mid.width, mid.height)
  var length = 2 * (mid.width + mid.height)
  for (a, b) in corners {
    let (x, y) = (a * midFit, b * midFit)
    // Subtract the square corner and add a quarter of the ellipse's perimeter.
    length -= x + y
    length += .pi / 4 * (3 * (x + y) - sqrt((3 * x + y) * (x + 3 * y)))
  }
  let (l, t) = (min(w, widths[3]), min(h, widths[0]))
  let (r, bottom) = (min(widths[1], w - l), min(widths[2], h - t))
  let joins = radii.indices.map { i -> (CGPoint, CGPoint) in
    let (left, top) = (i == 0 || i == 3, i < 2)
    let (x, y) = (left ? l : r, top ? t : bottom)
    let (a, b) = (inner[i].0 * fit, inner[i].1 * fit)
    let divisor = x * b + y * a
    let chord = divisor > 0 ? 1 + a * b / divisor : 1
    let distance = hypot(x, y)
    let pad = distance > 0 ? 1 / distance : 0
    func point(_ t: CGFloat) -> CGPoint {
      CGPoint(x: left ? t * x : w - t * x, y: top ? t * y : h - t * y)
    }
    // Pad the diagonal past the inner curve, but stop halfway to the next corner.
    // Otherwise one side can paint over the opposite side when the inner box collapses.
    let across = (insideW + a - inner[i ^ 1].0 * fit) / 2
    let down = (insideH + b - inner[3 - i].1 * fit) / 2
    var end = chord + pad
    if x > 0 { end = min(end, 1 + across / x) }
    if y > 0 { end = min(end, 1 + down / y) }
    return (point(-pad), point(end))
  }
  return (roundedBoxPath(mid.minX, mid.minY, mid.width, mid.height, corners), length, joins)
}

@MainActor
func borderPatternsHook(_ host: SessionView, _ p: ExactScenePaint) -> UInt32 {
  guard p.top > 0 || p.right > 0 || p.bottom > 0 || p.left > 0 else { return 0 }
  let row: ExactSceneBorderPattern? = host.snapshot?.row(p.node, .borderpattern)
  return row?.styles ?? 0
}

@MainActor
func borderStrokeHook(
  _: SessionView, _ p: ExactScenePaint, _ patterns: UInt32, _ size: CGSize,
  _ widths: [CGFloat], _ radii: Radii
) -> BorderStroke? {
  guard patterns != 0 else { return nil }
  let outline = midline(p, size, widths, radii)
  let single = outline == nil && widths.filter { $0 > 0 }.count == 1
  return { i, edge, clip in
    let style = SceneKernelBorderStyle(rawValue: patterns >> (8 * i) & 255)
    guard style == .dashed || style == .dotted else { return }
    let (width, dotted) = (widths[i], style == .dotted)
    let round = dotted && width > 3
    if outline != nil {
      let box = CGRect(origin: .zero, size: size)
      for layer in [edge, clip] {
        (layer.frame, layer.bounds) = (box, box)
      }
    }
    let color = edge.fillColor
    let stroke: CAShapeLayer
    if single {
      // One divider has no adjacent sides to clip against.
      stroke = edge
      clip.path = edge.path
      clip.fillRule = .evenOdd
    } else {
      stroke = CAShapeLayer()
      let band = CAShapeLayer()
      for part in [stroke, band] {
        suppressLayerActions(part)
        part.frame = edge.bounds
        part.bounds = edge.bounds
        part.contentsScale = edge.contentsScale
      }
      band.fillRule = .evenOdd
      band.path = edge.path
      stroke.mask = band
      edge.path = nil
      edge.addSublayer(stroke)
    }
    let length: CGFloat
    if let outline {
      (stroke.path, length) = (outline.path, outline.length)
      let a = outline.joins[i]
      let b = outline.joins[(i + 1) % 4]
      let quad = CGMutablePath()
      quad.addLines(between: [a.outer, a.inner, b.inner, b.outer])
      quad.closeSubpath()
      clip.path = quad
    } else {
      let horizontal = i % 2 == 0
      length = horizontal ? size.width : size.height
      let across = horizontal ? size.height : size.width
      let offset = i == 0 || i == 3 ? width / 2 : across - width / 2
      func point(_ u: CGFloat) -> CGPoint {
        horizontal ? CGPoint(x: u, y: offset) : CGPoint(x: offset, y: u)
      }
      let line = CGMutablePath()
      // Square dots start at the far edge. Centre round dots one radius from the start.
      let start = round ? width / 2 : 0
      let reverse = dotted && !round
      line.move(to: point(reverse ? length : start))
      line.addLine(to: point(reverse ? 0 : start + length))
      stroke.path = line
    }
    stroke.strokeColor = color
    stroke.fillColor = nil
    stroke.lineWidth = width
    stroke.lineCap = round ? .round : .butt
    stroke.lineDashPattern = intervals(length, width, dotted: dotted, closed: outline != nil)
  }
}
