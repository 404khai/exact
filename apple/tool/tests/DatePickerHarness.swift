import Foundation

// A control that also fires on setDate catches feedback from scene application.
struct UIAction {
  let run: (UIAction) -> Void
  init(_ run: @escaping (UIAction) -> Void) { self.run = run }
}
class UIDatePicker {
  enum Mode { case date }
  enum Style { case compact }
  enum Event { case valueChanged }
  var datePickerMode: Mode?
  var preferredDatePickerStyle: Style?
  var calendar = Calendar.current
  var timeZone: TimeZone?
  var minimumDate: Date?
  var maximumDate: Date?
  var date = Date()
  var isEnabled = true
  var accessibilityLabel: String?
  var accessibilityValue: String?
  var tag = 7
  var actions = [UIAction]()
  func addAction(_ action: UIAction, for event: Event) { actions.append(action) }
  func setDate(_ day: Date, animated: Bool) {
    date = day
    for action in actions { action.run(action) }
  }
}

enum Table { case formcontrol }
struct ExactSceneFormControl {
  let flags: UInt32
  let min: Float
  let max: Float
}
struct Input {
  struct Target { let generation: UInt32 = 42 }
  let target = Target()
}
final class Snapshot {
  var day = "2024-02-29"
  var blocked = false
  var limits: ExactSceneFormControl?
  func row(_ id: UInt32, _ table: Table) -> ExactSceneFormControl? { limits }
  func inert(_ id: UInt32) -> Bool { blocked }
  func text(_ id: UInt32) -> String { day }
  func name(_ id: UInt32) -> String { "Sample date" }
  func nativeTarget(_ id: UInt32) -> Input? { id == 7 ? Input() : nil }
  func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool { generation == 42 }
}

final class SessionView {
  enum Kind { case controlinput, controlchange }
  var snapshot: Snapshot?
  var views = [UInt32: UIDatePicker]()
  var events = [String]()
  @discardableResult func nativeInput(_ input: Input, _ kind: Kind, value: String) -> Bool {
    events.append("\(kind) \(value)")
    return true
  }
}

let view = SessionView()
let scene = Snapshot()
view.snapshot = scene
let picker = SceneDatePicker()
view.views[7] = picker
scene.limits = ExactSceneFormControl(flags: 24, min: 19723, max: 20088)
view.syncDatePicker(7)
precondition(picker.calendar.identifier == .gregorian && picker.timeZone == .gmt)
precondition(picker.preferredDatePickerStyle == .compact && picker.datePickerMode == .date)
precondition(picker.accessibilityLabel == "Sample date" && picker.accessibilityValue == scene.day)
precondition(picker.date.timeIntervalSince1970 == 1_709_164_800)
precondition(picker.minimumDate?.timeIntervalSince1970 == 1_704_067_200)
precondition(picker.maximumDate?.timeIntervalSince1970 == 1_735_603_200)
scene.limits = nil
let local = Date.ISO8601FormatStyle(timeZone: .current).year().month().day()
let utc = Date.ISO8601FormatStyle(timeZone: .gmt).year().month().day()
for bad in ["2023-02-29", "2024-1-2", "0000-01-01", "2024-03-10T00:00:00Z", ""] {
  let before = Date()
  scene.day = bad
  view.syncDatePicker(7)
  precondition(picker.accessibilityValue == nil)
  precondition([before, Date()].contains { local.format($0) == utc.format(picker.date) })
  precondition(picker.date == picker.calendar.startOfDay(for: picker.date))
}
scene.day = "2019-12-30"
view.syncDatePicker(7)
precondition(picker.minimumDate == nil && picker.maximumDate == nil)
precondition(picker.date.timeIntervalSince1970 == 1_577_664_000 && view.events.isEmpty)
picker.setDate(Date(timeIntervalSince1970: 1_710_028_800), animated: false)
precondition(view.events == ["controlinput 2024-03-10", "controlchange 2024-03-10"])
scene.blocked = true
picker.setDate(Date(), animated: false)
scene.blocked = false
picker.isEnabled = false
view.syncDatePicker(7)
precondition(!picker.isEnabled)
picker.setDate(Date(), animated: false)
picker.isEnabled = true
view.syncDatePicker(7)
precondition(picker.isEnabled)
view.views.removeAll()
picker.setDate(Date(), animated: false)
precondition(view.events.count == 2)
