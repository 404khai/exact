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

#[test]
fn seeded_block_margin_trim_follows_adjoining_edges() {
    let page = r#"<div id="t" style="margin-trim:block; border:1px solid; position:relative"
        data-expected-height="39">
      <div style="margin-block:19px 7px; height:10px" data-offset-y="0"></div>
      <div style="margin-block:5px 24px; border:1px solid" data-offset-y="17">
        <div style="height:10px; margin-bottom:8px"></div>
      </div>
      <div style="margin-block:9px -12px; height:0" data-offset-y="37">
        <div style="margin-block:-30px 41px" data-offset-y="37"></div>
      </div>
    </div>"#;
    admit(page, CHECK);
    let untrimmed = fixture(
        &page.replace("margin-trim:block", "margin-trim:none"),
        CHECK,
        crate::seeds::HARNESS,
    );
    assert!(matches!(untrimmed.outcome, Outcome::Differs(_)));
}

#[test]
fn seeded_trim_preserves_computed_margins_across_relayout() {
    let page = r#"<div id="t" style="border:1px solid;margin-trim:block-end" data-expected-height="32">
      <div style="margin-block:20px 8px;height:10px"
           data-expected-margin-top="20" data-expected-margin-bottom="8"></div>
    </div>"#;
    admit(
        page,
        r#"<script>
          checkLayout('#t', false);
          t.style.marginTrim = 'block-start';
          t.setAttribute('data-expected-height', '20');
          checkLayout('#t', false);
          t.style.marginTrim = 'none';
          t.setAttribute('data-expected-height', '40');
          checkLayout('#t');
        </script>"#,
    );
}

#[test]
fn seeded_trim_refuses_unmodelled_edges() {
    refuse(
        r#"<body style="margin-trim:block-start"><br><div id="t" style="height:5px;margin-top:30px" data-expected-margin-top="30"></div>"#,
        CHECK,
        "margin-trim forced break",
    );
    refuse(
        r#"<style>#t::before {content:'';display:block;height:10px;margin-top:20px}</style>
        <div id="t" style="border:1px solid;margin-trim:block-start" data-expected-height="12"></div>"#,
        r#"<script>checkLayout('#t',false); t.style.marginTrim='none'; t.setAttribute('data-expected-height','32'); checkLayout('#t');</script>"#,
        "margin-trim generated box",
    );
    refuse(
        r#"<div id="t" style="margin-trim:block" data-expected-height="0"><div style="height:20%"></div></div>"#,
        CHECK,
        "margin-trim requires layout",
    );
}

#[test]
fn seeded_stretch_fallbacks_follow_the_size_cascade() {
    let page = |style: &str| {
        format!(
            r#"<div style="display:flex;align-items:start"><div id="t" style="{style}" data-expected-height="60"></div><div style="height:60px"></div></div>"#
        )
    };
    admit(
        &page("height:-moz-available!important;height:-webkit-fill-available;height:stretch"),
        CHECK,
    );
    admit(&page("block-size:-webkit-fill-available"), CHECK);
    admit(
        r#"<div style="height:90px"><div id="t" style="height:60px;height:-moz-available!important" data-expected-height="60"></div></div>"#,
        CHECK,
    );
    refuse(
        &page("height:60px"),
        r#"<script>document.body.offsetTop; document.getElementById('t').style.height = '-moz-available'; checkLayout('#t');</script>"#,
        "value height",
    );
    refuse(&page("height:-unknown-available"), CHECK, "value height");
    refuse(
        &page("flex-basis:-webkit-fill-available"),
        CHECK,
        "value flex-basis",
    );
}
