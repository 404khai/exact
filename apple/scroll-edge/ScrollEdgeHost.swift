import ObjectiveC
import UIKit

@MainActor private final class ScrollEdgeHostAssocKey {
  static let token = ScrollEdgeHostAssocKey()
}

/// Opt-in UIKit iOS 26+ `UIScrollView` edge-effect presenter (`LLP 1172.002` E7, `P9` opt-in link
/// unit, `P12` session-scoped via associated object on `SessionView`).
///
/// Applies `Table::ScrollEdge` (`effect`: `0=automatic`, `1=soft`, `2=hard`, `3=none`) uniformly
/// onto `UIScrollView.{top,right,bottom,left}EdgeEffect` on iOS 26+, preserves departing
/// navigation views during pop transitions, restores defaults on removal/recycle/detach, and
/// links zero symbols on apps that do not declare scroll-edge effects (`+0 B` on `apps/hello`).
@MainActor
final class ScrollEdgeHost {
  private var active: Set<UInt32> = []

  private static func assocKey() -> UnsafeRawPointer {
    UnsafeRawPointer(Unmanaged.passUnretained(ScrollEdgeHostAssocKey.token).toOpaque())
  }

  static func attached(to view: SessionView) -> ScrollEdgeHost? {
    objc_getAssociatedObject(view, assocKey()) as? ScrollEdgeHost
  }

  static func ensure(on view: SessionView) -> ScrollEdgeHost {
    if let existing = attached(to: view) { return existing }
    let host = ScrollEdgeHost()
    objc_setAssociatedObject(view, assocKey(), host, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return host
  }

  static func detach(from view: SessionView) {
    guard let host = attached(to: view) else { return }
    for id in host.active {
      if let child = view.views[id] {
        resetEffects(on: child)
      }
    }
    host.active.removeAll()
    objc_setAssociatedObject(view, assocKey(), nil, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
  }

  private static func scrollView(for view: UIView) -> UIScrollView? {
    guard let scroll = view as? UIScrollView, !(scroll is UITextView) else { return nil }
    return scroll
  }

  @available(iOS 26.0, *)
  private static func style(for code: UInt32) -> UIScrollEdgeEffect.Style {
    switch code {
    case 1: return .soft
    case 2: return .hard
    default: return .automatic
    }
  }

  @available(iOS 26.0, *)
  private static func apply(_ edge: UIScrollEdgeEffect, effect code: UInt32) {
    let targetStyle = style(for: code)
    let targetHidden = code == 3
    if edge.style != targetStyle { edge.style = targetStyle }
    if edge.isHidden != targetHidden { edge.isHidden = targetHidden }
  }

  private static func applyEffect(_ code: UInt32, to scroll: UIScrollView) {
    guard #available(iOS 26.0, *) else { return }
    apply(scroll.topEdgeEffect, effect: code)
    apply(scroll.rightEdgeEffect, effect: code)
    apply(scroll.bottomEdgeEffect, effect: code)
    apply(scroll.leftEdgeEffect, effect: code)
  }

  static func resetEffects(on view: UIView) {
    guard let scroll = scrollView(for: view) else { return }
    applyEffect(0, to: scroll)
  }

  func isTracking(_ id: UInt32) -> Bool {
    active.contains(id)
  }

  func sync(_ id: UInt32, on session: SessionView) {
    guard let view = session.views[id], let scroll = Self.scrollView(for: view) else {
      active.remove(id)
      return
    }
    guard let snapshot = session.snapshot,
      let row: ExactSceneScrollEdge = snapshot.row(id, .scrolledge),
      row.effect != 0
    else {
      if active.remove(id) != nil {
        Self.applyEffect(0, to: scroll)
      }
      return
    }
    active.insert(id)
    Self.applyEffect(row.effect, to: scroll)
  }

  func retire(_ id: UInt32, _ view: UIView?, keepingDisplay: Bool) {
    if active.remove(id) != nil, !keepingDisplay, let view {
      Self.resetEffects(on: view)
    }
  }

  func resetRecycled(_ id: UInt32, _ view: UIView) {
    active.remove(id)
    Self.resetEffects(on: view)
  }
}

extension SessionView {
  func syncScrollEdgeFace(_ id: UInt32) {
    if let view = views[id], view is UIScrollView, !(view is UITextView),
      let snapshot, snapshot.row(id, .scrolledge) as ExactSceneScrollEdge? != nil
    {
      ScrollEdgeHost.ensure(on: self).sync(id, on: self)
    } else {
      ScrollEdgeHost.attached(to: self)?.sync(id, on: self)
    }
  }

  func retireScrollEdge(_ id: UInt32, _ view: UIView?, keepingDisplay: Bool) {
    ScrollEdgeHost.attached(to: self)?.retire(id, view, keepingDisplay: keepingDisplay)
  }

  func resetRecycledScrollEdgeView(_ id: UInt32, _ view: UIView) {
    ScrollEdgeHost.attached(to: self)?.resetRecycled(id, view)
  }

  func detachScrollEdgeHost() {
    ScrollEdgeHost.detach(from: self)
  }
}
