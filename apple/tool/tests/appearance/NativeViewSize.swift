import UIKit

let exactModule: ExactModule.Type = SizeModule.self

final class SizeModule: ExactModule {
  override class var views: [String: ExactNativeFactory] {
    [
      "measured-panel": ExactNativeFactory(for: SizeModule.self) { module, _, events in
        MeasuredPanel(module.context, events)
      }
    ]
  }
}

final class MeasuredPanel: ExactNativeInstance {
  private let child = UIView()
  private var ticket: ExactTicket?
  private let first = CGSize(width: 61, height: 28)
  private let second = CGSize(width: 73, height: 32)
  private var step = 0
  override var view: UIView { child }

  init(_ context: ExactModuleContext, _ events: ExactNativeEvents) {
    super.init(events: events)
    events.intrinsicSize(CGSize(width: 35, height: 10))
    events.intrinsicSize(first)
    events.intrinsicSize(CGSize(width: 0, height: 28))
    ticket = context.frames { [weak self] _ in self?.check() }
  }

  private func check() {
    guard let box = child.superview as? SceneNativeViewContainer, box.window != nil else { return }
    box.layoutIfNeeded()
    let actual = child.bounds.size
    guard actual == box.bounds.size else { return }
    switch step {
    case 0 where actual == first:
      step = 1
      events.intrinsicSize(second)
    case 1 where actual == second:
      step = 2
      events.intrinsicSize(.zero)
    case 2 where actual == .zero:
      step = 3
      events.intrinsicSize(first)
    case 3 where actual == first:
      ticket?.stop()
      let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
      try? "visible".write(
        to: dir.appendingPathComponent("result"), atomically: true, encoding: .utf8)
    default:
      break
    }
  }

  override func destroy() { ticket?.stop() }
}
