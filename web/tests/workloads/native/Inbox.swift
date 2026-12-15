import UIKit

@MainActor
enum Inbox {
  struct Failure: Error {
    let key: String
  }

  /// The driver swipes up inside the list and returns once the gesture has ended.
  static func run(_ session: SessionView, fling: () async throws -> Void) async throws
    -> [String: Double]
  {
    var results: [String: Double] = [:]
    func view(_ key: String) -> UIView? {
      session.views.values.first { $0.accessibilityIdentifier == key }
    }
    func expect(_ id: String, _ value: String) async throws {
      let deadline = CACurrentMediaTime() + 2
      while (view(id) as? UILabel)?.text != value {
        guard CACurrentMediaTime() < deadline else { throw Failure(key: id) }
        try await Task.sleep(nanoseconds: 2_000_000)
      }
    }
    func timed(_ button: String, _ id: String, _ value: String) async throws {
      guard let control = view(button) as? UIControl, control.isEnabled else {
        throw Failure(key: button)
      }
      let start = CACurrentMediaTime()
      control.sendActions(for: .touchUpInside)
      try await expect(id, value)
      results[button + "_ms"] = (CACurrentMediaTime() - start) * 1000
    }
    try await expect("count", "200")
    try await expect("cursor", "0")
    try await timed("switch", "cursor", "50000")
    try await timed("archive", "cursor", "50001")
    try await expect("count", "199")
    try await timed("undo", "cursor", "50000")
    try await expect("count", "200")
    try await timed("search", "mode", "Search")
    guard let query = view("query") as? UITextField else { throw Failure(key: "query") }
    query.text = "invoice"
    query.sendActions(for: .editingChanged)
    try await expect("count", "40")
    query.text = ""
    query.sendActions(for: .editingChanged)
    try await expect("count", "200")
    try await timed("dismiss", "mode", "Updates")
    try await timed("palette", "mode", "Commands")
    guard let filter = view("query") as? UITextField else { throw Failure(key: "commands") }
    filter.text = "Undo"
    filter.sendActions(for: .editingChanged)
    try await timed("winner", "runs", "1")
    try await expect("mode", "Updates")
    guard let list = view("rows") as? UIScrollView else { throw Failure(key: "rows") }
    try await fling()
    let deadline = CACurrentMediaTime() + 5
    while list.isDragging || list.isDecelerating {
      guard CACurrentMediaTime() < deadline else { throw Failure(key: "settle") }
      try await Task.sleep(nanoseconds: 16_000_000)
    }
    let offset = list.contentOffset.y
    guard offset >= 36 && offset < 7200 else { throw Failure(key: "offset") }
    let id = 50000 + Int(offset / 36) + 2
    try await timed("thread-\(id)", "cursor", String(id))
    results["offset_pt"] = offset
    return results
  }
}
