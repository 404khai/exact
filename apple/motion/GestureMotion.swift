extension ExactGestureBridge.Sample {
  fileprivate var motionTransform: MotionRestTransform {
    MotionRestTransform(offset: offset, scale: scale, angle: angle)
  }
}

@MainActor func gestureMotionPose(_ view: SessionView, _ id: UInt32) -> (
  transform: MotionRestTransform, alpha: CGFloat
)? {
  guard let pose = GestureSessionHost.sample(in: view, for: id) else { return nil }
  return (pose.motionTransform, pose.alpha)
}

@MainActor func gestureMotionVisual(
  _ view: SessionView?, _ node: UInt64, _ pose: ExactGestureBridge.Sample
) -> (CATransform3D, CGFloat)? {
  guard let view, let id = UInt32(exactly: node) else { return nil }
  return MotionHost.attached(to: view)?.gestureVisual(
    for: id, rest: pose.motionTransform, alpha: pose.alpha)
}
