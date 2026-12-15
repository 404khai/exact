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
  let allowed = OpenURLDecoder.schemes([
    "LSApplicationQueriesSchemes": ["sms"],
    "CFBundleURLTypes": [["CFBundleURLSchemes": ["exact3", "com.Example.Notes"]]],
  ])
  for text in [
    "https://example.com/a?b=c", "HTTP://example.com", "mailto:a@example.com",
    "tel:+15555550100", "sms:+15555550100", "exact3:///notes", "com.example.notes:/x",
    "app-settings:",
  ] {
    expect(OpenURLDecoder.url(text, allowing: allowed) != nil, "opens \(text)")
  }
  for text in [
    "javascript:alert(1)", "data:text/html,hi", "file:///etc/hosts", "vscode://file/a",
    "example.com", "/relative", "", "app-settings:root",
  ] {
    expect(OpenURLDecoder.url(text, allowing: allowed) == nil, "refuses \(text)")
  }
  let declared = OpenURLDecoder.schemes([
    "LSApplicationQueriesSchemes": ["javascript"],
    "CFBundleURLTypes": [["CFBundleURLSchemes": ["DATA"]]],
  ])
  for text in ["javascript:alert(1)", "data:text/html,hi"] {
    expect(OpenURLDecoder.url(text, allowing: declared) == nil, "refuses declared \(text)")
  }

  // Words from the wire: a complete URL opens, a refused scheme or a bad scalar does not.
  var decoder = OpenURLDecoder()
  for (address, bad) in [
    ("https://example.com/", false), ("javascript:x", false), ("https://example.com/", true),
    ("mailto:a@example.com", false),
  ] {
    decoder.apply(57, 0)
    for scalar in address.unicodeScalars { decoder.apply(58, scalar.value) }
    if bad { decoder.apply(58, 0xD800) }
    decoder.apply(59, 0)
  }
  let opened = UIApplication.shared.opened.map(\.absoluteString)
  expect(opened == ["https://example.com/", "mailto:a@example.com"], "opened \(opened)")
  return passed
}

exit(MainActor.assumeIsolated { checkOpenURL() } ? 0 : 1)
