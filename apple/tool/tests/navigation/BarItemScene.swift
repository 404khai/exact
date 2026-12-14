import Foundation
import UIKit

enum SceneTable: UInt32 {
  case chrome = 1
  case chromeitem = 2
  case covered = 3
  case paint = 4
}

struct ExactScenePaint {
  var background_light: UInt32 = 0x0000_ffff
  var background_dark: UInt32 = 0xff00_00ff
  var top_left_x: Float = 18
  var top_left_y: Float = 18
  var top_right_x: Float = 18
  var top_right_y: Float = 18
  var bottom_right_x: Float = 18
  var bottom_right_y: Float = 18
  var bottom_left_x: Float = 18
  var bottom_left_y: Float = 18
}

struct ExactSceneEntry {
  var visit: UInt64
  var node: UInt32
  var outlet: UInt32
  var column: UInt32
}

struct ExactSceneChrome {
  var node: UInt32
  var bar: UInt32
  var mode: UInt32
  var large: UInt32
  var scroll: UInt32
  var header: UInt32
  var back: UInt32 = 0
}

struct ExactSceneChromeItem {
  var node: UInt32
  var route: UInt32
  var header: UInt32
  var ordinal: UInt32
  var flags: UInt32
}

struct ExactSceneCovered {
  var node: UInt32
  var whole: UInt32
}

enum SceneKind: UInt32 { case button, field, box, image, text }

struct ExactSceneNode {
  var kind = SceneKind.button.rawValue
  var node: UInt32
  var generation: UInt32
}
