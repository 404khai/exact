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
