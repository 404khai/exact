import UIKit

/// A fresh dashboard session per trial. The field and button take the same
/// UIKit actions as the interactive app. Read the labels that the host applied.
@MainActor
enum Dashboard {
  enum Failure: Error, CustomStringConvertible {
    case missingControl
    case wrongResult(Int)
    case badMode

    var description: String {
      switch self {
      case .missingControl: return "Dashboard controls are missing or the counters were not reset"
      case .wrongResult(let end): return "Wrong result at batch ending in \(end)"
      case .badMode: return "Unknown dashboard mode"
      }
    }
  }

  static func run(_ session: SessionView, mode: String) async throws -> [String: Any] {
    func view(_ key: String) -> UIView? {
      session.views.values.first { $0.accessibilityIdentifier == key }
    }
    func text(_ key: String) -> String? {
      (view(key) as? UILabel)?.text
    }
    func now() -> Double { CACurrentMediaTime() * 1000 }
    guard mode == "uncapped" || mode == "interaction" || mode == "paced" else {
      throw Failure.badMode
    }
    guard let field = view("feed") as? UITextField, let mark = view("mark") as? UIControl,
      mark.isEnabled, text("receipt") == "0,0", text("clicks") == "0"
    else { throw Failure.missingControl }

    var latencies: [Double] = []
    var taps = 0
    var dispatch = 0.0
    let start = now()
    for end in stride(from: 100, through: 10000, by: 100) {
      let before = now()
      for tick in (end - 99)...end {
        field.text = String(tick)
        field.sendActions(for: .editingChanged)
      }
      dispatch += now() - before
      let expected = "\(end),\(end)"
      let quote = String(end + 7)
      let interact = mode == "interaction"
      let tap = interact || [100, 3000, 6000].contains(end)
      let sent = now()
      if tap {
        taps += 1
        mark.sendActions(for: .touchUpInside)
      }
      // Yield to the host without inserting a timer between delivered batches.
      while text("receipt") != expected || text("quote-7") != quote
        || text("clicks") != String(taps)
      {
        guard now() - sent < 1500 else { throw Failure.wrongResult(end) }
        await withCheckedContinuation { continuation in
          DispatchQueue.main.async { continuation.resume() }
        }
      }
      if interact { latencies.append(now() - sent) }
      if mode == "paced" && end < 10000 {
        let remaining = start + Double(end) / 10 - now()
        if remaining > 0 { try await Task.sleep(nanoseconds: UInt64(remaining * 1_000_000)) }
      }
    }
    let elapsed = now() - start
    var result: [String: Any] = [
      "mode": mode, "elapsedMs": elapsed, "dispatchMs": dispatch,
      "eventsPerSec": 10_000_000 / elapsed,
      "samples": 10000, "batches": 100, "marks": taps,
    ]
    if mode == "interaction" {
      result["interactionMs"] = latencies
      result["p95Ms"] = latencies.sorted()[94]
    }
    return result
  }
}
