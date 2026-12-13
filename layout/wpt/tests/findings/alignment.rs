use super::*;

#[test]
fn seeded_anonymous_body_lines_preserve_local_item_geometry() {
    let page = r#"First line.
        <div style="display:grid;position:relative;grid-template-columns:30px 20px">
          <div class="item" style="grid-column:2" data-offset-x="30"></div>
        </div>
        Next line.
        <div style="display:flex;position:relative;width:100px;border:2px solid">
          <div style="display:flex;flex-direction:column;height:50px;justify-content:flex-end">
            <div class="item" style="height:30px" data-offset-y="20" data-expected-height="30"></div>
          </div>
        </div>"#;
    let check = "<script>checkLayout('.item')</script>";
    let run = fixture(page, check, crate::seeds::HARNESS);
    assert!(matches!(run.outcome, Outcome::Matched), "{:?}", run.outcome);
    assert_eq!((run.reading.elements, run.reading.expectations), (2, 3));
    let html = run.html.unwrap();
    assert!(html.contains("First line.") && html.contains("Next line."));
    assert!(html.contains(">checkLayout('.item')</script>"), "{html}");
    let changed = page.replace(r#"data-offset-y="20""#, r#"data-offset-y="21""#);
    assert!(matches!(
        fixture(&changed, check, crate::seeds::HARNESS).outcome,
        Outcome::Differs(diff) if diff.attribute == "data-offset-y" && diff.got == "20"
    ));
}

#[test]
fn seeded_anonymous_body_lines_require_independent_geometry() {
    let page = r#"Label<div id="t" style="display:flex;position:relative">
        <div data-offset-y="0"></div></div>"#;
    for unsafe_page in [
        page.replace("position:relative", "position:static"),
        page.replace("position:relative", "position:static")
            .replace("data-offset-y", "data-expected-height"),
        page.replace(r#"id="t""#, r#"id="t" data-offset-y="0""#),
        page.replace("data-offset-y", "data-expected-client-height"),
        page.replace("data-offset-y", "data-expected-scroll-height"),
        page.replace("display:flex", "display:inline-flex"),
        page.replace("></div>", ">Text</div>"),
        page.replace("Label", "<p>Label</p>"),
        page.replace("Label", r#"<div style="float:left"></div>Label"#),
        page.replace("Label", r#"<div style="position:absolute"></div>Label"#),
        page.replace("Label", r#"<body data-expected-height="0">Label"#),
        page.replace("Label", r#"<body style="height:100px">Label"#),
        page.replace(
            "Label",
            "<style>#t::before { content:''; display:block }</style>Label",
        ),
    ] {
        refuse(&unsafe_page, CHECK, "font");
    }
    refuse(
        page,
        r#"<script>document.getElementById('t').style.height = '50px'; checkLayout('#t');</script>"#,
        "font",
    );
}

#[test]
fn atomic_vertical_align_uses_the_line_edges() {
    let page = format!(
        r#"{AHEM}<div id="t" style="position:relative;font:10px/1 Ahem" data-expected-height="30"><div
        style="display:inline-block;width:10px;height:30px;vertical-align:top"></div><div
        style="display:inline-grid;width:10px;height:10px;vertical-align:bottom" data-offset-y="20"></div></div>"#
    );
    admit(&page, READY);
    let top = page.replace("bottom", "top");
    let stale = fixture(&top, READY, crate::seeds::HARNESS);
    assert!(matches!(stale.outcome, Outcome::Differs(d)
        if d.attribute == "data-offset-y" && d.got == "0"));
    admit(
        &top.replace(r#"data-offset-y="20""#, r#"data-offset-y="0""#),
        READY,
    );
    admit(
        r#"<div id="t" style="display:inline-flex;vertical-align:baseline;width:10px" data-expected-width="10"></div>"#,
        CHECK,
    );
    refuse(
        &page.replace("bottom", "middle"),
        READY,
        "value vertical-align",
    );
    refuse(
        &page.replace("inline-grid", "grid"),
        READY,
        "vertical-align context",
    );
}

#[test]
fn atomic_vertical_align_does_not_shift_anonymous_text() {
    use exact_layout::{LayoutTree, VerticalAlign};
    let html = crate::Html::parse_document(&format!(
        r#"<!doctype html>{}{AHEM}<body style="font:10px/1 Ahem"><div id="t" style="display:inline-block;vertical-align:bottom"
        data-expected-width="20">X<span>Y</span></div>{READY}"#,
        crate::seeds::HARNESS
    ));
    let files = crate::seeds::fixture_files();
    let doc = crate::Document::parse(&html, "seed.html", &files).unwrap();
    let case = crate::model::convert(&doc, "seed.html", &files, &crate::Font::read(None).unwrap())
        .unwrap();
    let index = doc.elements.iter().position(|e| e.name == "div").unwrap();
    let container = case.nodes[index];
    let tree = case.tree();
    assert_eq!(
        tree.text_style(container).vertical_align,
        VerticalAlign::Bottom
    );
    assert_eq!(tree.children(container).len(), 2);
    for &child in tree.children(container) {
        assert_eq!(
            tree.text_style(child).vertical_align,
            VerticalAlign::Baseline
        );
    }
}

#[test]
fn aligned_body_offsets_require_measured_spaces() {
    let page = format!(
        r#"{AHEM}<body style="margin:0;font:10px/1 Ahem;position:relative"><div
        style="display:inline-block;vertical-align:top;width:20px;height:10px"></div> <div
        id="t" style="display:inline-block;vertical-align:top;width:20px;height:10px"
        data-offset-x="30"></div>"#
    );
    admit(&page, READY);
    refuse(&page, CHECK, "font");
}

#[test]
fn atomic_group_spaces_require_local_sizes() {
    let page = r#"<div id="t" style="width:40px;margin-bottom:10px">
        <div style="display:inline-grid;vertical-align:top;width:20px;height:10px">
            <div style="height:100%" data-expected-height="10"></div>
        </div> <div style="display:inline-grid;vertical-align:bottom;width:20px;height:10px"
            data-expected-width="20"></div></div>"#;
    admit(page, CHECK);
    for unsafe_page in [
        page.replace("id=", r#"data-expected-height="20" id="#),
        page.replace("data-expected-width", "data-expected-client-width"),
        page.replace("data-expected-width", "data-offset-x"),
        page.replace("width:20px", "width:auto"),
        page.replace("</div> <div", "</div>X<div"),
        page.replace("width:40px", "width:40px;white-space:pre"),
        format!(r#"<div style="float:left"></div>{page}"#),
    ] {
        refuse(&unsafe_page, CHECK, "font");
    }
}

#[test]
fn aligned_inline_containers_recheck_every_box_sizing_write() {
    let script = r#"<script>function measure() {
        checkLayout('.box');
        // The stretched border box should keep its size.
        for (let item of document.querySelectorAll(".box")) {
            item.style.boxSizing = "border-box";
        }
        checkLayout('.box');
    }</script><body onload="measure()">"#;
    let group = r#"<div style="display:inline-block;vertical-align:top;position:relative;width:50px;height:40px">
        <div class="box" style="position:absolute;inset:0;width:stretch;height:20px;border:2px solid"
            data-expected-width="50"></div></div>"#;
    let page = format!("{script}{group}{group}");
    let run = fixture(&page, "", crate::seeds::HARNESS);
    assert!(matches!(run.outcome, Outcome::Matched), "{:?}", run.outcome);
    assert_eq!(
        (
            run.reading.calls,
            run.reading.harness_tests,
            run.reading.expectations
        ),
        (2, 4, 4)
    );
    let changed = group.replace(
        r#"data-expected-width="50""#,
        r#"data-expected-height="24""#,
    );
    for source in [
        format!("{script}{changed}{group}"),
        format!("{script}{group}{changed}"),
    ] {
        let stale = fixture(&source, "", crate::seeds::HARNESS);
        assert!(
            matches!(&stale.outcome, Outcome::Differs(d)
            if d.attribute == "data-expected-height" && d.got == "20"),
            "{:?}",
            stale.outcome
        );
    }
    for bad in [
        page.replace("item.style", "other.style"),
        page.replace("item", "document"),
        page.replace(".box\"", ".other\""),
        page.replace("border-box", "inherit"),
        page.replace("item.style", "extra(); item.style"),
        page.replace("class=\"box\"", "class=\"other\""),
        page.replace(
            "width:stretch",
            "box-sizing:content-box!important;width:stretch",
        ),
        format!("<style>[style] {{width:20px}}</style>{page}"),
        format!("{script}{}", group.repeat(255)),
    ] {
        refuse(&bad, "", "script");
    }
    let atom = r#"<div class="box" style="display:inline-block;vertical-align:top" data-offset-x="0"></div>"#;
    refuse(&format!("{script}{atom} {atom}"), "", "font");
}
