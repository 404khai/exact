import UIKit

extension SessionView {
  func applyFieldCommands(_ owner: UnsafeMutableRawPointer, _ ack: ExactSceneAcknowledgement?) {
    guard session == owner else { return }
    // Responder changes may reenter the host. Finish borrowing Core first.
    var commands: [(UInt32, UInt32)] = []
    let receive: @convention(c) (UnsafeMutableRawPointer?, UInt32, UInt32) -> Void = {
      context, kind, argument in
      context!.assumingMemoryBound(to: [(UInt32, UInt32)].self).pointee.append((kind, argument))
    }
    _ = withUnsafeMutablePointer(to: &commands) { buffer in
      if var ack {
        return acknowledgeFieldCommands(owner, &ack, buffer, receive)
      }
      return takeFieldCommands(owner, buffer, receive)
    }
    for (kind, argument) in commands {
      guard session == owner else { return }
      switch kind {
      case 2:
        guard window?.isKeyWindow == true, let snapshot, let node = snapshot.node(argument),
          node.flags & SceneFlag.disabled == 0, !snapshot.inert(argument),
          let field = views[argument] as? any TextInputView, field.textInputHost === self,
          field.textInputIsEnabled, field.isDescendant(of: self), field.canBecomeFirstResponder
        else { continue }
        var ancestor: UIView? = field
        while let view = ancestor, !view.isHidden, view.isUserInteractionEnabled {
          ancestor = view.superview
        }
        if ancestor == nil { field.becomeFirstResponder() }
      case 3:
        endEditing(false)
      default:
        break
      }
    }
  }
}
