import AppKit

/// Assemble a single acknowledged command before entering the system picker.
@MainActor final class MacShare: NSObject, @MainActor NSSharingServicePickerDelegate {
  private struct Request {
    var origin: UInt32?
    var title = ""
    var text = ""
    var url = ""
    var pictures: [UInt32] = []
  }
  private var request: Request?
  private var subject = ""
  private(set) var picker: NSSharingServicePicker?

  func apply(_ host: SessionView, _ kind: UInt32, _ arg: UInt32) {
    switch kind {
    case 10, 53:
      request = Request(origin: kind == 10 ? arg : nil)
    case 11...13:
      guard let scalar = Unicode.Scalar(arg) else {
        request = nil
        return
      }
      if kind == 11 {
        request?.title.unicodeScalars.append(scalar)
      } else if kind == 12 {
        request?.text.unicodeScalars.append(scalar)
      } else {
        request?.url.unicodeScalars.append(scalar)
      }
    case 14:
      request?.pictures.append(arg)
    case 15:
      let next = request
      request = nil
      guard arg == 1, let next, present(next, in: host) else {
        NSLog(
          "Share unavailable. Check the URL and mounted #id pictures. File paths require a grant.")
        return
      }
    default: break
    }
  }

  private func present(_ request: Request, in host: SessionView) -> Bool {
    guard let owner = macInputWindow(host), let content = owner.contentView else { return false }
    func mounted(_ id: UInt32) -> NSView? {
      guard let view = host.views[id], view.window === owner, !view.isHiddenOrHasHiddenAncestor,
        !view.bounds.isEmpty, host.snapshot?.node(id) != nil
      else { return nil }
      return view
    }
    var items: [Any] = []
    if !request.text.isEmpty { items.append(request.text) }
    if !request.url.isEmpty {
      guard let url = URL(string: request.url), url.scheme != nil, !url.isFileURL else {
        return false
      }
      items.append(url)
    }
    var anchor = request.origin.flatMap(mounted)
    if anchor?.visibleRect.isEmpty == true { anchor = nil }
    for id in request.pictures {
      guard let view = mounted(id), macPictureReady(view),
        let pixels = view.bitmapImageRepForCachingDisplay(in: view.bounds)
      else { return false }
      view.cacheDisplay(in: view.bounds, to: pixels)
      let image = NSImage(size: view.bounds.size)
      image.addRepresentation(pixels)
      if !request.title.isEmpty { image.accessibilityDescription = request.title }
      items.append(image)
      if anchor == nil && !view.visibleRect.isEmpty { anchor = view }
    }
    guard !items.isEmpty else { return false }
    let view = anchor ?? content
    let rect =
      anchor?.visibleRect
      ?? NSRect(x: content.bounds.midX, y: content.bounds.midY, width: 1, height: 1)
    let next = NSSharingServicePicker(items: items)
    next.delegate = self
    subject = request.title
    picker = next
    next.show(relativeTo: rect, of: view, preferredEdge: .minY)
    return true
  }

  func sharingServicePicker(
    _ sender: AppKit.NSSharingServicePicker, didChoose service: NSSharingService?
  ) {
    guard sender === picker else { return }
    if !subject.isEmpty { service?.subject = subject }
    picker = nil
    subject = ""
  }
}
