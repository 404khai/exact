use super::*;
use crate::state::work_tests::allocation_work;

#[test]
fn projected_numeric_updates_share_storage_across_rows() {
    fn sample(n: usize, seed: bool) -> (usize, usize) {
        let items = (1..=n)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let source = format!(
            r#"component App:
  state t = 0
  task animate mount:
    every(8, advance)
  action advance():
    t = t + 1
  derive data = [{items}]
  view:
    column(width=800, height=600, position="relative", overflow="hidden"):
      for i in data key=i:
        box(position="absolute", left=i + t, top=i - t, width=i, height=14)
"#
        );
        let plan = Plan::decode(&contract::compile(&source).unwrap().encode()).unwrap();
        let mut s = crate::boot(&plan, 1, Default::default()).unwrap();
        if !seed {
            s.project_positions(|id| Some(id.slot)).unwrap();
        }
        s.action(ActionsId(0), &[]).unwrap();
        let work = allocation_work(|| {
            s.action(ActionsId(0), &[]).unwrap();
        });
        if !seed {
            let (revision, offsets) = s.presentation_offsets().unwrap();
            assert_eq!(revision, 2);
            assert_eq!(offsets.len(), n);
            assert!(offsets.iter().all(|&(_, x, y)| (x, y) == (2, -2)));
        }
        work
    }
    for seed in [false, true] {
        let small = sample(8, seed);
        let large = sample(256, seed);
        eprintln!("seed={seed} allocations and bytes {small:?} {large:?}");
        assert_eq!(large.0 <= small.0 + 4, !seed);
        assert_eq!(large.1 <= small.1 + 32 * 248, !seed);
    }
}

#[test]
fn projected_single_axis_restores_every_row_on_a_late_overflow() {
    let source = r#"component App:
  state t = 0
  task animate mount:
    every(8, advance)
  action advance():
    t = t + 1
  derive data = [1, 2, 3]
  view:
    column(width=160, height=100, position="relative", overflow="hidden"):
      for i in data key=i:
        box(position="absolute", left=i, top=(t == 2 && i == 3 ? 30000 : t - i * 1000), width=2, height=i)
"#;
    let plan = Plan::decode(&contract::compile(source).unwrap().encode()).unwrap();
    let mut s = crate::boot(&plan, 1, Default::default()).unwrap();
    let mut plain = crate::boot(&plan, 1, Default::default()).unwrap();
    s.project_positions(|id| Some(id.slot)).unwrap();
    for step in 1..=3 {
        s.action(ActionsId(0), &[]).unwrap();
        plain.action(ActionsId(0), &[]).unwrap();
        if step == 1 {
            let (_, offsets) = s.presentation_offsets().unwrap();
            assert_eq!(offsets.len(), 3);
            assert!(offsets.iter().all(|&(_, x, y)| (x, y) == (0, 1)));
        } else {
            assert!(s.presentation_offsets().is_none());
            for index in 1..=3 {
                let id = s.reader().node_at(index).unwrap().id;
                assert_eq!(s.row_fields(id), plain.row_fields(id));
                assert_eq!(
                    *s.core().computed_style(id).unwrap(),
                    *plain.core().computed_style(id).unwrap()
                );
            }
        }
    }
}
