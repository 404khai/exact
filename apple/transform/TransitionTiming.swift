import QuartzCore

extension ExactSceneTransitionTiming {
  func animation(_ key: String, from: Any, to: CGFloat, now: CFTimeInterval) -> CABasicAnimation {
    let animation: CABasicAnimation
    if curve == 5 {
      let spring = CASpringAnimation(keyPath: key)
      spring.mass = CGFloat(mass)
      spring.stiffness = CGFloat(stiffness)
      spring.damping = CGFloat(damping)
      animation = spring
    } else {
      animation = CABasicAnimation(keyPath: key)
      switch curve {
      case 1: animation.timingFunction = CAMediaTimingFunction(controlPoints: 0.25, 0.1, 0.25, 1)
      case 2: animation.timingFunction = CAMediaTimingFunction(name: .easeIn)
      case 3: animation.timingFunction = CAMediaTimingFunction(name: .easeOut)
      case 4: animation.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
      case 6: animation.timingFunction = CAMediaTimingFunction(controlPoints: x1, y1, x2, y2)
      default: animation.timingFunction = CAMediaTimingFunction(name: .linear)
      }
    }
    animation.fromValue = from
    if duration == 0 {
      // A delayed step holds the old value until removal exposes the new model value.
      animation.toValue = from
      animation.duration = Double(delay)
    } else {
      animation.toValue = to
      animation.duration = Double(duration)
      animation.beginTime = now + Double(delay)
      if delay > 0 { animation.fillMode = .backwards }
    }
    return animation
  }
}
