import UIKit

extension SessionView {
  // Concrete overloads are linked only for the commands the plan uses.
  @inline(__always) private func focusEditor<T>(_ id: T) {}
  @inline(__always) private func revealElement<T>(_ batch: T) {}

  @discardableResult
  func applyFieldCommands(_ owner: UnsafeMutableRawPointer, _ ack: ExactSceneAcknowledgement?)
    -> Bool
  {
    guard session == owner else { return false }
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
    var explicit = false
    var start = commands.startIndex
    for (index, command) in commands.enumerated() {
      guard session == owner else { return true }
      let (kind, argument) = command
      switch kind {
      #if FIELD
        case 2:
          explicit = true
          focusEditor(argument)
        case 3:
          explicit = true
          if let window, window.isKeyWindow, !window.isHidden,
            let input = KeyboardHost.firstResponder(in: window),
            KeyboardHost.owns(input, in: self)
          {
            _ = input.endEditing(false)
          }
      #endif
      case 16...47, 55:
        revealElement(commands[start...index])
      case 48...54:
        continue
      default:
        break
      }
      start = index + 1
    }
    return explicit
  }
}
