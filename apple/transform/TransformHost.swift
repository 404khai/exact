import ObjectiveC
import UIKit

private final class TransformHostAssocKey {
  static let token = TransformHostAssocKey()
}

/// Presents box transforms on view, paint and shadow layers in one transaction.
@MainActor
final class TransformHost {
  private var active: Set<UInt32> = []

  private static func assocKey() -> UnsafeRawPointer {
    UnsafeRawPointer(Unmanaged.passUnretained(TransformHostAssocKey.token).toOpaque())
  }

  static func attached(to view: SessionView) -> TransformHost? {
    objc_getAssociatedObject(view, assocKey()) as? TransformHost
  }

  static func ensure(on view: SessionView) -> TransformHost {
    if let existing = attached(to: view) { return existing }
    let host = TransformHost()
    objc_setAssociatedObject(view, assocKey(), host, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return host
  }

  static func detach(from view: SessionView) {
    guard let host = attached(to: view) else { return }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for id in host.active {
      host.applyMatrix(CATransform3DIdentity, to: id, on: view)
    }
    CATransaction.commit()
    host.active.removeAll()
    objc_setAssociatedObject(view, assocKey(), nil, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
  }

  private func applyMatrix(_ matrix: CATransform3D, to id: UInt32, on session: SessionView) {
    if let view = session.views[id] {
      view.layer.transform = matrix
    }
    #if APPEARANCE
      if !session.layers.isEmpty, let paintLayer = session.layers[id] {
        paintLayer.transform = matrix
      }
    #endif
    syncBoxShadowTransformHook(session, id, matrix)
  }

  private func matrix(_ row: ExactSceneTransform, x: CGFloat, y: CGFloat) -> CATransform3D {
    var transform = CATransform3DMakeTranslation(x, y, CGFloat(row.tz))
    transform.m11 = CGFloat(row.scale)
    transform.m22 = CGFloat(row.scale)
    return transform
  }

  private func applyPixelOnlyDelta(
    _ upserts: UnsafeBufferPointer<ExactSceneTransform>,
    on session: SessionView
  ) {
    let views = session.views
    #if APPEARANCE
      let hasPaintLayers = !session.layers.isEmpty
    #else
      let hasPaintLayers = false
    #endif
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    if !hasPaintLayers {
      for row in upserts {
        guard let view = views[row.node] else { continue }
        let transform = matrix(row, x: CGFloat(row.tx), y: CGFloat(row.ty))
        view.layer.transform = transform
        active.insert(row.node)
        syncBoxShadowTransformHook(session, row.node, view.layer.transform)
      }
    } else {
      for row in upserts {
        applyRow(row, on: session)
      }
    }
    CATransaction.commit()
  }

  private func applyRow(_ row: ExactSceneTransform, on session: SessionView) {
    let id = row.node
    let dx: CGFloat
    let dy: CGFloat
    if row.tx_pct == 0 && row.ty_pct == 0 {
      dx = CGFloat(row.tx)
      dy = CGFloat(row.ty)
    } else {
      let bounds: CGSize
      if let view = session.views[id] {
        bounds = view.bounds.size
      } else if let n = session.snapshot?.node(id) {
        bounds = CGSize(width: CGFloat(n.width), height: CGFloat(n.height))
      } else {
        bounds = .zero
      }
      dx = CGFloat(row.tx) + CGFloat(row.tx_pct) * 0.01 * bounds.width
      dy = CGFloat(row.ty) + CGFloat(row.ty_pct) * 0.01 * bounds.height
    }
    active.insert(id)
    applyMatrix(matrix(row, x: dx, y: dy), to: id, on: session)
  }

  func sync(_ id: UInt32, on session: SessionView) {
    guard let snapshot = session.snapshot,
      let row: ExactSceneTransform = snapshot.row(id, .transform)
    else {
      if active.remove(id) != nil {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        applyMatrix(CATransform3DIdentity, to: id, on: session)
        CATransaction.commit()
      }
      return
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    applyRow(row, on: session)
    CATransaction.commit()
  }

  func applyDelta(_ revision: SceneRevision, on session: SessionView) {
    let upserts = revision.transforms
    var removedIds: [UInt32] = []
    for r in revision.removals where r.table == SceneTable.transform.rawValue {
      removedIds.append(UInt32(truncatingIfNeeded: r.key))
    }
    guard !upserts.isEmpty || !removedIds.isEmpty else { return }
    if removedIds.isEmpty {
      var allPixel = true
      for row in upserts {
        if row.tx_pct != 0 || row.ty_pct != 0 {
          allPixel = false
          break
        }
      }
      if allPixel {
        applyPixelOnlyDelta(upserts, on: session)
        return
      }
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for id in removedIds {
      active.remove(id)
      applyMatrix(CATransform3DIdentity, to: id, on: session)
    }
    for row in upserts {
      applyRow(row, on: session)
    }
    CATransaction.commit()
  }

  func retire(_ id: UInt32, on session: SessionView) {
    if active.remove(id) != nil {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      applyMatrix(CATransform3DIdentity, to: id, on: session)
      CATransaction.commit()
    }
  }

  func resetRecycled(_ id: UInt32, _ view: UIView) {
    active.remove(id)
    if !CATransform3DIsIdentity(view.layer.transform) {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      view.layer.transform = CATransform3DIdentity
      CATransaction.commit()
    }
  }
}

extension SessionView {
  func tryApplyTransformOnly(_ revision: SceneRevision, tables: UInt64, whole: Bool) -> Bool {
    guard !whole,
      tables == (UInt64(1) << UInt64(SceneTable.transform.rawValue))
    else {
      return false
    }
    for row in revision.transforms {
      if views[row.node] == nil { return false }
    }
    for r in revision.removals where r.table == SceneTable.transform.rawValue {
      let id = UInt32(truncatingIfNeeded: r.key)
      if views[id] == nil { return false }
      if let n = snapshot?.node(id), snapshot?.tier(n) != .view { return false }
    }
    TransformHost.ensure(on: self).applyDelta(revision, on: self)
    return true
  }

  func applyTransformDelta(_ revision: SceneRevision) {
    if !revision.transforms.isEmpty
      || revision.removals.contains(where: { $0.table == SceneTable.transform.rawValue })
    {
      TransformHost.ensure(on: self).applyDelta(revision, on: self)
    }
  }

  func syncTransform(_ id: UInt32) {
    if let snapshot, snapshot.row(id, .transform) as ExactSceneTransform? != nil {
      TransformHost.ensure(on: self).sync(id, on: self)
    } else {
      TransformHost.attached(to: self)?.retire(id, on: self)
    }
  }

  func retireTransform(_ id: UInt32) {
    TransformHost.attached(to: self)?.retire(id, on: self)
  }

  func resetRecycledTransformView(_ id: UInt32, _ view: UIView) {
    TransformHost.attached(to: self)?.resetRecycled(id, view)
  }

  func detachTransformHost() {
    TransformHost.detach(from: self)
  }
}
