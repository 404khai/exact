use super::*;

#[test]
fn seeded_normal_flow_sibling_sizes_do_not_need_the_preceding_line_metrics() {
    let page = r#"<p>Leading text</p><div id="t" style="width:80px"><div style="padding-top:25%" data-expected-height="20"></div></div>"#;
    admit(page, CHECK);
    let resize = r#"<script>document.body.offsetTop; document.getElementById('t').style.width = '120px'; checkLayout('#t');</script>"#;
    let changed = fixture(page, resize, crate::seeds::HARNESS);
    assert!(matches!(changed.outcome, Outcome::Differs(d) if d.got == "30"));
    assert!(changed.html.unwrap().contains(">Leading text</p>"));
    admit(&page.replace("\"20\"", "\"30\""), resize);

    for unsafe_page in [
        page.replace("<p>", "<pre>").replace("</p>", "</pre>"),
        page.replace("<p>", "<p data-expected-height=\"12\">"),
        page.replace("<p>", "<p dir=\"rtl\">"),
        format!(r#"<body data-expected-height="40">{page}"#),
        format!("<style>body {{ width: max-content }}</style>{page}"),
        format!("<style>p {{ float: left }}</style>{page}"),
        format!("<style>body::before {{ content:''; display:block }}</style>{page}"),
        page.replace("Leading text", "<span>Leading text</span>"),
        page.replace("</p>", "</p>more text"),
        page.replace("</p>", "</p><span></span>"),
        page.replace("width:80px", "float:left;width:80px"),
        page.replace("width:80px", "position:absolute;width:80px"),
        page.replace("data-expected-height", "data-offset-y"),
        page.replace("data-expected-height", "data-expected-client-height"),
    ] {
        refuse(&unsafe_page, CHECK, "font");
    }
    for change in [
        "document.getElementById('t').setAttribute('data-total-y','20')",
        "document.getElementById('t').style.position = 'absolute'",
        "document.body.style.width = '120px'",
    ] {
        let script = format!("<script>{change}; checkLayout('#t');</script>");
        refuse(page, &script, "font");
    }
}
