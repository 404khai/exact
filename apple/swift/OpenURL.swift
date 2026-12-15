import UIKit

extension SessionView {
  // The acknowledged batch must contain one complete URL (LLP 1258.001 D3).
  @MainActor func openURLCommand(_ words: ArraySlice<(UInt32, UInt32)>) {
    guard words.first?.0 == 57, words.last?.0 == 59 else { return }
    var text = ""
    for (kind, value) in words.dropFirst().dropLast() {
      guard kind == 58, let scalar = Unicode.Scalar(value) else { return }
      text.unicodeScalars.append(scalar)
    }
    guard let url = Self.allowedURL(text, in: Bundle.main.infoDictionary ?? [:]) else {
      NSLog("Exact refused the URL. Check the scheme against open_url.schemes in app.json.")
      return
    }
    // A URL can contain a token. Log only its scheme.
    let scheme = url.scheme ?? ""
    UIApplication.shared.open(url) { opened in
      if !opened {
        NSLog("No app opened the %@ URL. Install an app that handles that scheme.", scheme)
      }
    }
  }

  @MainActor static func allowedURL(_ text: String, in info: [String: Any]) -> URL? {
    if text == "app-settings:" { return URL(string: UIApplication.openSettingsURLString) }
    guard let url = URL(string: text), let scheme = url.scheme?.lowercased() else { return nil }
    switch scheme {
    case "http", "https", "mailto", "tel": return url
    case "file", "filesystem", "javascript", "vbscript", "data", "blob", "about", "view-source",
      "jar", "intent", "content", "app-settings":
      return nil
    default:
      var declared = info["LSApplicationQueriesSchemes"] as? [String] ?? []
      for type in info["CFBundleURLTypes"] as? [[String: Any]] ?? [] {
        declared += type["CFBundleURLSchemes"] as? [String] ?? []
      }
      return declared.contains { $0.lowercased() == scheme } ? url : nil
    }
  }
}
