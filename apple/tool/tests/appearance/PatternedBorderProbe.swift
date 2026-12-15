@main @MainActor
struct PatternedBorderProbe {
  static func main() {
    let host = SessionView()
    let layer = CALayer()
    precondition(MemoryLayout<ExactScenePaint>.stride == 92)
    precondition(
      MemoryLayout<LayerPaint>.stride == MemoryLayout<(ExactScenePaint, CGSize, Int)>.stride)
    var p = ExactScenePaint()
    p.node = 42
    var pattern = ExactSceneBorderPattern()
    pattern.node = p.node
    p.top = 1
    p.top_light = .max
    p.top_dark = .max

    func render(_ width: Int, _ height: Int, scale: Int = 2) -> [UInt8] {
      let (w, h) = (width * scale, height * scale)
      layer.contentsScale = CGFloat(scale)
      let size = CGSize(width: width, height: height)
      layer.frame = CGRect(origin: .zero, size: size)
      host.snapshot!.pattern = pattern.styles == 0 ? nil : pattern
      host.paint(p, size, on: layer)
      var pixels = [UInt8](repeating: 0, count: w * h)
      pixels.withUnsafeMutableBytes { bytes in
        let ctx = CGContext(
          data: bytes.baseAddress, width: w, height: h, bitsPerComponent: 8,
          bytesPerRow: w, space: CGColorSpaceCreateDeviceGray(),
          bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: CGFloat(scale), y: -CGFloat(scale))
        layer.render(in: ctx)
      }
      return pixels
    }

    pattern.styles = SceneKernelBorderStyle.dashed.rawValue
    // At 23 points five 3-point dashes and four 2-point gaps fit exactly.
    let dashes = (0..<92).map { UInt8(($0 % 46) % 10 < 6 ? 255 : 0) }
    precondition(render(23, 1) == dashes, "a dashed divider must begin and end in ink")

    pattern.styles = SceneKernelBorderStyle.dotted.rawValue
    let dots = (0..<92).map { UInt8(($0 % 46) % 4 < 2 ? 255 : 0) }
    precondition(render(23, 1) == dots, "thin dots alternate one width of ink and space")

    pattern.styles = 0
    let solid = render(23, 1)
    precondition(solid != dashes && solid.allSatisfy { $0 == 255 }, "solid must retire the pattern")

    pattern.styles = SceneKernelBorderStyle.dashed.rawValue
    precondition(render(5, 1).allSatisfy { $0 == 255 }, "a short divider must stay visible")

    p.right = 2
    p.right_light = .max
    p.right_dark = .max
    pattern.styles = SceneKernelBorderStyle.dashed.rawValue << 8
    let mixed = render(32, 22)
    let edge = (0..<44).map { mixed[$0 * 64 + 62] }
    precondition(edge.contains(0) && edge.contains(255), "the second byte styles the right edge")
    precondition(mixed.prefix(60).allSatisfy { $0 == 255 }, "the adjacent side stays solid")

    p.right = 0
    p.top = 4
    pattern.styles = SceneKernelBorderStyle.dotted.rawValue
    let thick = render(20, 4)
    precondition(thick[0] < 8 && thick[4 * 40 + 4] > 247, "wide dots must have round caps")

    // Two half-point strokes sharing a clip can darken the opposite edge at 3×.
    p.top = 0.5
    p.right = 0.5
    p.bottom = 0.5
    p.left = 0.5
    p.left_light = .max
    p.left_dark = .max
    p.bottom_light = .max
    p.bottom_dark = .max
    pattern.styles = SceneKernelBorderStyle.dashed.rawValue * 0x0101_0101
    p.top_left_x = 11
    p.top_left_y = 11
    p.top_right_x = 11
    p.top_right_y = 11
    p.bottom_right_x = 11
    p.bottom_right_y = 11
    p.bottom_left_x = 11
    p.bottom_left_y = 11
    let curved = render(117, 49, scale: 3)
    let inner = curved[(351 + 33)..<(702 - 33)]
    precondition(curved[0] == 0 && inner.contains(0), "keep the rounded outline and its gaps")
    precondition((55...73).contains(inner.max()!), "only the top side paints its inner edge")

    func corners(_ radius: Float) {
      (p.top_left_x, p.top_left_y, p.top_right_x, p.top_right_y) = (radius, radius, radius, radius)
      (p.bottom_left_x, p.bottom_left_y) = (radius, radius)
      (p.bottom_right_x, p.bottom_right_y) = (radius, radius)
    }
    for scale in [2, 3] {
      (p.top, p.right, p.bottom, p.left) = (10, 2, 10, 2)
      corners(20)
      let reduced = render(100, 40, scale: scale)
      corners(100)
      precondition(
        render(100, 40, scale: scale) == reduced, "reduce overlapping radii before inset")

      (p.top, p.right, p.bottom, p.left) = (6, 1, 6, 1)
      corners(5)
      let tight = render(100, 10, scale: scale)
      // Exact 2 covers 2706 samples at 2× and 6056 at 3× when the inner box collapses.
      let ink = tight.filter { $0 > 127 }.count
      precondition(abs(ink - (scale == 2 ? 2706 : 6056)) <= 20, "collapsed border dropped dashes")
    }

    for scale in [2, 3] {
      corners(5)
      (p.top, p.right, p.bottom, p.left) = (5, 1, 5, 1)
      pattern.styles = SceneKernelBorderStyle.dashed.rawValue * 0x0101_0101
      let half: UInt32 = 0xffff_ff80
      (p.top_light, p.right_light, p.bottom_light, p.left_light) = (half, half, half, half)
      (p.top_dark, p.right_dark, p.bottom_dark, p.left_dark) = (half, half, half, half)
      let touching = render(100, 10, scale: scale)
      precondition(touching.max() == 128, "opposing dashes must not paint the same band twice")

      (p.top_light, p.right_light, p.bottom_light, p.left_light) = (0, 0, .max, 0)
      (p.top_dark, p.right_dark, p.bottom_dark, p.left_dark) = (0, 0, .max, 0)
      pattern.styles = SceneKernelBorderStyle.dashed.rawValue << 16
      let bottom = render(100, 10, scale: scale)
      precondition(bottom.contains(255) && bottom.prefix(bottom.count / 2).allSatisfy { $0 == 0 })

      (p.top, p.right, p.bottom, p.left) = (2, 2, 2, 12)
      (p.right_light, p.right_dark, p.bottom_light, p.bottom_dark) = (.max, .max, 0, 0)
      pattern.styles = SceneKernelBorderStyle.dashed.rawValue << 8
      precondition(render(10, 40, scale: scale).allSatisfy { $0 == 0 }, "covered edge leaked ink")
    }
  }
}
