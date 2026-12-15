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
