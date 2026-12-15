use super::*;

#[test]
fn contained_header_moves_a_long_document_without_visiting_the_rows() {
    let plan = compile(&r#"
routes nav
  home "/"
component App
  view
    main width="100%" height="100%"
      for e in stack(nav) key=e.id
        column navigationKey=`${e.id}` width="100%" height=180 testId="owner"
          scroll flex=1 testId="list"
            text "A row whose text must wrap when its available width becomes narrower." testId="row"
ROWS
            column height=24 testId="last"
"#.replace("ROWS", &"            column height=44\n".repeat(128)));
    let mut engine = CoreEngine::new(&plan, 1, host(sample_at(466., 678.).viewport())).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    sync_snapshot(&mut engine, &mut scene);
    let id = mounted(&mut engine, &scene, "owner");
    let mut report = OwnerSample {
        width: 466.,
        height: 678.,
        cover: 0,
        safe_area: SafeAreaInsets {
            top: 106.,
            right: 84.,
            bottom: 34.,
            left: 0.,
        },
    };
    assert_eq!(
        engine.update_controller(id, report, None, [16., 16.]),
        Verdict::Accepted
    );
    sync_snapshot(&mut engine, &mut scene);
    let last = node_frame(&mut engine, &scene, "last");
    let mut worst = 0;
    for top in [98., 90., 82., 47., 106.] {
        report.safe_area.top = top;
        assert_eq!(
            engine.update_controller(id, report, None, [16., 16.]),
            Verdict::Accepted
        );
        let work = engine.work().unwrap().1;
        worst = worst.max(work.child_visits);
        sync_snapshot(&mut engine, &mut scene);
        assert_eq!(
            node_frame(&mut engine, &scene, "owner"),
            (0., top, 382., 644. - top)
        );
        assert_eq!(node_frame(&mut engine, &scene, "list").3, 644. - top);
        assert_eq!(node_frame(&mut engine, &scene, "last"), last);
    }
    report.width = 215.;
    assert_eq!(
        engine.update_controller(id, report, None, [16., 16.]),
        Verdict::Accepted
    );
    sync_snapshot(&mut engine, &mut scene);
    assert!(node_frame(&mut engine, &scene, "last").1 > last.1);
    assert!(
        worst < 20,
        "visited {worst} children for a change in height only"
    );
}

#[test]
fn navigation_clearance_keeps_matching_sources_at_zero() {
    let plan = compile(
        r#"
routes nav
  home "/"
component App
  view
    main viewport-fit="cover" width="100%" height="100%"
      for e in stack(nav) key=e.id
        column navigationKey=`${e.id}` position="absolute" inset=0 navigationBar="auto" navigationScroll="choices" testId="options"
          scroll id="choices" testId="choices" position="absolute" inset=0 padding-top="max(96px, var(--exact-safe-area-inset-top, 0px))" padding-right="env(safe-area-inset-right)" padding-bottom="var(--exact-safe-area-corners-inset-bottom, 0px)" padding-left="max(12px, env(safe-area-inset-right))"
            column height=1200
          scroll testId="fixed" width=200 height=180 padding-top=96
            column height=600
"#,
    );
    let mut engine = CoreEngine::new(&plan, 1, host(sample_at(800., 600.).viewport())).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    sync_snapshot(&mut engine, &mut scene);
    let owner = mounted(&mut engine, &scene, "options");
    let choices = node_id(&mut engine, "choices");
    let fixed = node_id(&mut engine, "fixed");
    let mut report = OwnerSample {
        width: 412.,
        height: 301.,
        cover: 1,
        safe_area: SafeAreaInsets::default(),
    };
    assert_eq!(engine.update_owner(owner, Some(report)), Verdict::Accepted);
    sync_snapshot(&mut engine, &mut scene);
    let revision = scene.header.revision;
    assert!(engine.navigation_clearance(revision - 1, choices).is_none());
    let ordinary = engine.navigation_clearance(revision, fixed).unwrap();
    assert_eq!((ordinary.padding.top, ordinary.edges), (96., 0));
    for top in [0., 18., 46., 12., 0.] {
        report.safe_area.top = top;
        assert_eq!(engine.update_owner(owner, Some(report)), Verdict::Idle);
        let value = engine.navigation_clearance(revision, choices).unwrap();
        assert_eq!(value.edges, 0b0111);
        assert_eq!((value.padding.top, value.credit.top), (96., top));
        let legacy = engine.scroll_clearance(revision, choices).unwrap();
        assert_eq!(value.padding, legacy.padding);
        assert_eq!(value.credit, legacy.credit);
    }
}
