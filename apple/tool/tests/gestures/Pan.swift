@main struct PanProbe {
  @MainActor static func main() {
    let gate = ScrollPolicyPan(target: nil, action: nil)
    var moves: [CGPoint] = []
    var releases: [CGPoint] = []
    gate.deliver = { release, point in
      if release { releases.append(point) } else { moves.append(point) }
    }
    gate.policy = 3 | 4 | 8
    let scroll = UIScrollView()
    precondition(gate.canPrevent(scroll.panGestureRecognizer))
    precondition(gate.accepts(CGPoint(x: -20, y: 8)))
    precondition(!gate.accepts(CGPoint(x: 4, y: -9)))
    gate.policy = 2 | 4 | 8
    precondition(!gate.accepts(CGPoint(x: -20, y: 8)))
    precondition(gate.accepts(CGPoint(x: 4, y: -9)))
    func sample(_ state: UIGestureRecognizer.State, _ x: CGFloat, _ y: CGFloat) {
      gate.track(state, translation: CGPoint(x: x, y: y), velocity: CGPoint(x: -612, y: 2))
    }
    sample(.failed, 0, 0)
    precondition(releases.isEmpty)
    gate.touchDown(CGPoint(x: 84, y: 155))
    sample(.began, 86, 170)
    sample(.changed, 88, 173)
    sample(.ended, 87, 177)
    gate.reset()
    precondition(moves == [CGPoint(x: 2, y: 15), CGPoint(x: 2, y: 3), CGPoint(x: -1, y: 4)])
    precondition(releases == [CGPoint(x: -612, y: 2)])
    sample(.began, 0, 0)
    sample(.changed, 0, -17)
    sample(.cancelled, 0, -100)
    sample(.ended, 0, -100)
    precondition(moves.count == 4 && moves.last == CGPoint(x: 0, y: -17))
    precondition(releases.count == 2 && releases.last == .zero)
    gate.reset()
    gate.touchDown(CGPoint(x: -4.25, y: 83))
    sample(.began, 1.5, 80)
    sample(.failed, 1.5, 78)
    sample(.cancelled, 1.5, 77)
    precondition(moves.last == CGPoint(x: 5.75, y: -3))
    precondition(releases == [CGPoint(x: -612, y: 2), .zero, .zero])
    gate.reset()
    let outer = UIView()
    let inner = UIView()
    outer.addSubview(inner)
    let child = ScrollPolicyPan(target: nil, action: nil)
    child.deliver = { _, _ in }
    outer.addGestureRecognizer(gate)
    inner.addGestureRecognizer(child)
    precondition(gate.gestureRecognizer(gate, shouldRequireFailureOf: child))
    precondition(!child.gestureRecognizer(child, shouldRequireFailureOf: gate))
    precondition(!gate.gestureRecognizer(gate, shouldRecognizeSimultaneouslyWith: child))
    gate.policy = 4
    precondition(gate.accepts(CGPoint(x: 1, y: 2)))
    sample(.began, 2, 0)
    sample(.ended, 2, 0)
    precondition(moves.count == 6 && releases.count == 3)
    sample(.began, 0, 0)
    gate.retire()
    sample(.ended, 4, 3)
    precondition(moves.count == 6 && releases.count == 3)
    print("incremental pan passed")
  }
}
