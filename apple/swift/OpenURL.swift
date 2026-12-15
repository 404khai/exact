import UIKit

/// Opens each `openURL(url)` once the frame of the action that asked for it is shown
/// (LLP 1258.001 D3).
@MainActor func openURLCommands(_: SessionView) -> OpenURLDecoder {
  OpenURLDecoder()
}

struct OpenURLDecoder {
  // Nil once a word is not a Unicode scalar.
  private var text: String? = ""

  @MainActor mutating func apply(_ kind: UInt32, _ argument: UInt32) {
    switch kind {
    case 57:
      text = ""
    case 58:
      if let scalar = Unicode.Scalar(argument) {
        text?.unicodeScalars.append(scalar)
      } else {
        text = nil
      }
    default:
      Self.open(text)
      text = ""
    }
  }

  @MainActor static func open(_ text: String?) {
    guard let url = url(text, allowing: schemes(Bundle.main.infoDictionary ?? [:])) else {
      NSLog(
        "Exact refused: openURL opens an http, https, mailto or tel URL, app-settings:, the app's own scheme or one that open_url.schemes in app.json declares"
      )
      return
    }
    let scheme = url.scheme ?? ""
    UIApplication.shared.open(url) { opened in
      if !opened {
        NSLog("Exact refused: no app opened the %@: URL; install one that handles it", scheme)
      }
    }
  }

  /// The schemes `openURL` may hand to the system: the ones every host opens, those
  /// `open_url.schemes` declares (stamped as `LSApplicationQueriesSchemes`) and the app's own.
  /// A scheme that runs or reads content stays refused however it was declared.
  static func schemes(_ info: [String: Any]) -> Set<String> {
    var schemes: Set<String> = ["http", "https", "mailto", "tel"]
    var declared = info["LSApplicationQueriesSchemes"] as? [String] ?? []
    for type in info["CFBundleURLTypes"] as? [[String: Any]] ?? [] {
      declared += type["CFBundleURLSchemes"] as? [String] ?? []
    }
    schemes.formUnion(declared.map { $0.lowercased() })
    return schemes.subtracting([
      "file", "filesystem", "javascript", "vbscript", "data", "blob", "about", "view-source", "jar",
      "intent", "content",
    ])
  }

  /// `app-settings:` names this app's page in Settings. Refusals never log the URL, since
  /// it can carry a token.
  @MainActor static func url(_ text: String?, allowing schemes: Set<String>) -> URL? {
    if text == "app-settings:" { return URL(string: UIApplication.openSettingsURLString) }
    guard let text, let url = URL(string: text), let scheme = url.scheme?.lowercased(),
      schemes.contains(scheme)
    else { return nil }
    return url
  }
}
