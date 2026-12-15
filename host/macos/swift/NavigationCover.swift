@MainActor func macHeaderCovered(_ snapshot: Snapshot, _ id: UInt32) -> Bool {
  let cover: ExactSceneCovered? = snapshot.row(id, .covered)
  return (cover?.whole ?? 0) != 0
}

@MainActor func restoreMacCovers(
  _ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, _ inertRoots: inout [UInt32]
) {
  // Only lift a cover that hid this view. Placement reapplies zero scale.
  func uncover(_ id: UInt32) {
    if let view = host.views[id], view.isHidden, macHeaderCovered(snapshot, id) {
      view.isHidden = false
    }
  }
  if revision.header.whole != 0 {
    for id in host.views.keys { uncover(id) }
  } else {
    for row in revision.covered {
      if row.whole == 0 { uncover(row.node) }
      inertRoots.append(row.node)
    }
    for removal in revision.removals where removal.table == SceneTable.covered.rawValue {
      let id = UInt32(truncatingIfNeeded: removal.key)
      uncover(id)
      inertRoots.append(id)
    }
  }
}
