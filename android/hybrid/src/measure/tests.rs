use super::*;
use exact_scene::text::{Paragraph, TextRun};

#[derive(Default)]
struct Calls(Cell<usize>);

impl AndroidMeasure for Calls {
    fn measure(
        &self,
        text: &str,
        size: f32,
        weight: u16,
        line: f32,
        tabular: bool,
        width: f32,
    ) -> Metrics {
        self.0.set(self.0.get() + 1);
        FixedMeasure.measure(text, size, weight, line, tabular, width)
    }
}

fn ask(cache: &CachedMeasure<Calls>, runs: &[TextRun<'_>], width: f32) -> Metrics {
    cache.measure(&Measurement {
        runs,
        paragraph: Paragraph::initial(ResolvedStyle::initial()),
        width: AxisOffer::Definite(width),
        height: AxisOffer::MaxContent,
        exclusions: &[],
        atoms: Default::default(),
    })
}

#[test]
fn keep_a_recurring_label_when_a_long_list_fills_the_cache() {
    let cache = CachedMeasure::new(Calls::default());
    let style = ResolvedStyle::initial();
    let label = [TextRun::new("Draft", style)];
    for n in 0..MEASURE_CACHE_CAP * 2 {
        ask(&cache, &label, 100.0);
        ask(&cache, &[TextRun::new(n.to_string(), style)], 100.0);
    }
    assert_eq!(cache.inner.0.get(), MEASURE_CACHE_CAP * 2 + 1);
    assert!(cache.cache.borrow().len() <= MEASURE_CACHE_CAP);
}

#[test]
fn a_cold_session_allocates_no_table_and_an_entire_list_fits() {
    let cache = CachedMeasure::new(Calls::default());
    assert_eq!(cache.cache.borrow().capacity(), 0);
    for _ in 0..2 {
        for n in 0..MEASURE_CACHE_CAP {
            let row = TextRun::new(n.to_string(), ResolvedStyle::initial());
            ask(&cache, &[row], 120.0);
        }
        assert_eq!(cache.inner.0.get(), MEASURE_CACHE_CAP);
    }
}

#[test]
fn cache_distinguishes_text_style_and_width_while_reusing_equal_requests() {
    let cache = CachedMeasure::new(Calls::default());
    let base = ResolvedStyle::initial();
    let text = "a\0🌱";
    let mut family = base;
    family.font_family += 1;
    let mut bolder = base;
    bolder.font_weight += 1;
    let mut larger = base;
    larger.font_size += 1.0;
    let mut taller = base;
    taller.line_height = Some(19.0);
    let mut numeric = base;
    numeric.font_variant_numeric ^= 1;
    let cases = [
        (text, base, 100.0),
        (text, family, 100.0),
        (text, bolder, 100.0),
        (text, larger, 100.0),
        (text, taller, 100.0),
        (text, numeric, 100.0),
        (text, base, 10.0),
        ("a\0🌳", base, 100.0),
    ];
    for _ in 0..2 {
        for (value, style, width) in cases {
            let actual = ask(&cache, &[TextRun::new(value, style)], width);
            assert_eq!(
                actual,
                FixedMeasure.measure_paragraph(value, style, &[], width)
            );
        }
        assert_eq!(cache.inner.0.get(), cases.len());
    }
}

#[cfg(any(feature = "inline-text", not(exact_native)))]
#[test]
fn later_spans_and_their_boundaries_stay_in_the_key() {
    let cache = CachedMeasure::new(Calls::default());
    let a = ResolvedStyle::initial();
    let b = ResolvedStyle {
        font_weight: a.font_weight + 1,
        ..a
    };
    for _ in 0..2 {
        for (start, end, style) in [("🌱", "ab", a), ("🌱", "ab", b), ("🌱a", "b", b)] {
            let runs = [TextRun::new(start, a), TextRun::new(end, style)];
            ask(&cache, &runs, 120.0);
        }
        assert_eq!(cache.inner.0.get(), 3);
    }
}

#[test]
fn rolling_over_the_request_count_keeps_only_the_recent_rows() {
    let cache = CachedMeasure::new(Calls::default());
    let ask_row = |n: usize| {
        ask(
            &cache,
            &[TextRun::new(n.to_string(), ResolvedStyle::initial())],
            120.0,
        )
    };
    for n in 0..MEASURE_CACHE_CAP {
        ask_row(n);
    }
    cache.clock.set(u32::MAX - 1);
    for _ in 0..2 {
        for n in [0, 1, MEASURE_CACHE_CAP] {
            ask_row(n);
        }
    }
    assert_eq!(cache.inner.0.get(), MEASURE_CACHE_CAP + 1);
    assert_eq!(cache.cache.borrow().len(), 3);
}

#[test]
fn a_stream_without_reuse_releases_all_old_rows_at_capacity() {
    let cache = CachedMeasure::new(Calls::default());
    for n in 0..=MEASURE_CACHE_CAP {
        let row = TextRun::new(n.to_string(), ResolvedStyle::initial());
        ask(&cache, &[row], 100.0);
    }
    assert_eq!(cache.cache.borrow().len(), 1);
    assert_eq!(cache.inner.0.get(), MEASURE_CACHE_CAP + 1);
}
