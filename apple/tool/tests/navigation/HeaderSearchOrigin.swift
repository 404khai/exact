import UIKit

@MainActor
private final class HeaderSearch: UISearchController {
  final class Events {
    var origin: SearchListOrigin?
  }
  let events = Events()
}

extension FoldHostProbeMain {
  static func headerSearchOrigin() {
    let host = SessionView(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let page = UIViewController()
    let search = HeaderSearch(searchResultsController: nil)
    page.navigationItem.searchController = search
    host.controllers[42] = page
    host.snapshot?.header.revision = 9
    host.scrollInsets.locate(11, route: 7)
    let list = UIScrollView(frame: host.bounds)
    list.contentInsetAdjustmentBehavior = .never
    list.contentSize = CGSize(width: 390, height: 2108)
    host.views[11] = list
    host.addSubview(list)

    func apply(_ height: Float) {
      host.terms.keyboard.bottom = height
      host.applyReportedInsets()
    }
    func focusAtEnd() {
      apply(0)
      list.contentInset.bottom = 86
      list.contentOffset.y = 1350
      search.events.origin = SearchListOrigin(list)
      // Moving the toolbar reduces its clearance before the keyboard arrives.
      list.contentInset.bottom = 66
      list.contentOffset.y = 1330
    }
    check(SearchListOrigin(list) == nil, "header search captured the top")
    list.contentOffset.y = 220
    check(SearchListOrigin(list) == nil, "header search captured a middle row")
    focusAtEnd()
    check(takeSearchOrigin(host, 11, UIScrollView()) == nil, "another scroller took the origin")
    apply(347)
    check(list.contentInset.bottom == 413, "search lost keyboard clearance")
    check(list.contentOffset.y == 1350, "expanding search moved the list to the keyboard")
    check(search.events.origin == nil, "search reused a consumed origin")
    list.contentOffset.y = 1677
    apply(367)
    check(list.contentOffset.y == 1697, "later resizes stopped following the bottom")
    focusAtEnd()
    list.contentOffset.y = 400
    apply(347)
    check(list.contentOffset.y == 400, "search overrode a new reading position")
    focusAtEnd()
    list.contentSize.height -= 48
    list.contentOffset.y = 1282
    apply(347)
    check(list.contentOffset.y == 1629, "search restored a stale list extent")
    list.contentSize.height += 48
    focusAtEnd()
    host.entryByNode[7]?.visit = 43
    apply(347)
    check(list.contentOffset.y == 1677, "search reused a retired visit")
  }
}
