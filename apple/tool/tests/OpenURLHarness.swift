import Foundation

// The opener records each URL the system would receive.
final class SessionView {}
@MainActor final class UIApplication {
  static let openSettingsURLString = "app-settings:"
  static let shared = UIApplication()
  var opened: [URL] = []
  func open(_ url: URL, completionHandler: @escaping (Bool) -> Void) {
    opened.append(url)
    completionHandler(true)
  }
}

@MainActor func checkOpenURL() -> Bool {
  var passed = true
  func expect(_ condition: Bool, _ what: String) {
    if !condition {
      print("FAIL \(what)")
      passed = false
    }
  }
  let allowed: [String: Any] = [
    "LSApplicationQueriesSchemes": ["sms"],
    "CFBundleURLTypes": [["CFBundleURLSchemes": ["exact3", "com.Example.Notes"]]],
  ]
  for text in [
    "https://example.com/a?b=c", "HTTP://example.com", "mailto:a@example.com",
    "tel:+15555550100", "sms:+15555550100", "exact3:///notes", "com.example.notes:/x",
    "app-settings:",
  ] {
    expect(SessionView.allowedURL(text, in: allowed) != nil, "opens \(text)")
  }
  for text in [
    "javascript:alert(1)", "data:text/html,hi", "file:///etc/hosts", "vscode://file/a",
    "example.com", "/relative", "", "app-settings:root",
  ] {
    expect(SessionView.allowedURL(text, in: allowed) == nil, "refuses \(text)")
  }
  let declared: [String: Any] = [
    "LSApplicationQueriesSchemes": ["javascript"],
    "CFBundleURLTypes": [["CFBundleURLSchemes": ["DATA"]]],
  ]
  for text in ["javascript:alert(1)", "data:text/html,hi"] {
    expect(SessionView.allowedURL(text, in: declared) == nil, "refuses declared \(text)")
  }

  let view = SessionView()
  func words(_ text: String) -> [(UInt32, UInt32)] {
    text.unicodeScalars.map { (58, $0.value) }
  }
  let start: [(UInt32, UInt32)] = [(57, 0)]
  let end: [(UInt32, UInt32)] = [(59, 0)]
  let address = words("https://example.com/")
  for batch in [
    start + address + end,
    start + words("javascript:x") + end,
    start + address + [(58, 0xD800)] + end,
    address + end,
    start + address,
    start + address + start + end,
    start + words("mailto:a@example.com") + end,
  ] {
    view.openURLCommand(batch[...])
  }
  let opened = UIApplication.shared.opened.map(\.absoluteString)
  expect(opened == ["https://example.com/", "mailto:a@example.com"], "opened \(opened)")
  return passed
}

exit(MainActor.assumeIsolated { checkOpenURL() } ? 0 : 1)
