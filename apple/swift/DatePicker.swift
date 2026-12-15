import UIKit

final class SceneDatePicker: UIDatePicker {
  private let iso = Date.ISO8601FormatStyle(timeZone: .gmt).year().month().day()
  private var applying = false
  private weak var host: SessionView?

  func apply(_ view: SessionView, _ id: UInt32, _ snapshot: Snapshot) {
    applying = true
    defer { applying = false }
    if host == nil {
      host = view
      datePickerMode = .date
      preferredDatePickerStyle = .compact
      var gregorian = Calendar(identifier: .gregorian)
      gregorian.timeZone = .gmt
      calendar = gregorian
      timeZone = .gmt
      addAction(UIAction { [weak self] _ in self?.changed() }, for: .valueChanged)
    }

    // ColourScopes applies accent-color to tintColor, including inherited and dynamic colours.
    accessibilityLabel = snapshot.name(id)
    let bounds: ExactSceneFormControl? = snapshot.row(id, .formcontrol)
    func bound(_ bit: UInt32, _ days: Float?) -> Date? {
      guard let days, let bounds, bounds.flags & bit != 0 else { return nil }
      return Date(timeIntervalSince1970: Double(days) * 86_400)
    }
    let lower = bound(8, bounds?.min)
    var upper = bound(16, bounds?.max)
    if let lower, let end = upper, end < lower { upper = nil }
    if minimumDate != lower || maximumDate != upper {
      minimumDate = nil
      maximumDate = upper
      minimumDate = lower
    }

    let value = snapshot.text(id)
    let parsed = try? iso.parse(value)
    let valid = parsed.flatMap {
      value.utf8.count == 10 && !value.hasPrefix("0000") && iso.format($0) == value ? $0 : nil
    }
    func today() -> Date? {
      var local = Calendar(identifier: .gregorian)
      local.timeZone = Calendar.current.timeZone
      return calendar.date(from: local.dateComponents([.year, .month, .day], from: Date()))
    }
    guard var chosen = valid ?? today() else { return }
    if let lower { chosen = max(chosen, lower) }
    if let upper { chosen = min(chosen, upper) }
    if date != chosen { setDate(chosen, animated: false) }
    accessibilityValue = valid == nil ? nil : iso.format(chosen)
  }

  private func changed() {
    guard !applying, isEnabled, let host, let id = UInt32(exactly: tag),
      host.views[id] === self, let snapshot = host.snapshot, !snapshot.inert(id),
      let input = snapshot.nativeTarget(id),
      snapshot.acceptsTarget(id, generation: input.target.generation)
    else { return }
    let value = iso.format(date)
    accessibilityValue = value
    guard host.nativeInput(input, .controlinput, value: value) else { return }
    host.nativeInput(input, .controlchange, value: value)
  }
}

extension SessionView {
  func syncDatePicker(_ id: UInt32) {
    guard let picker = views[id] as? SceneDatePicker, let snapshot else { return }
    picker.apply(self, id, snapshot)
  }
}
