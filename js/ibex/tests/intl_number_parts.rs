#![cfg(feature = "intl")]
//! `Intl.NumberFormat.prototype.formatToParts` (expo/exact#5290).
//!
//! Every expectation below is Node's own `formatToParts` output for the same formatter,
//! recorded from Node 24 on 2026-12-17, so the cases cover each style and notation the
//! carrier formats rather than one happy path. Each case also asserts that the spans join
//! back into `format`'s answer, which the specification requires.

use exact_js_api::{EngineConfig, JsEngine};
use exact_js_ibex::IbexEngine;
use exact_js_ibex_compile::compile_module;
use exact_js_intl_pack::{pack_base, PackFilter};
use exact_plan::Value;

const MODULE: &str = r#"
function make(locale, style, notation, currency, display) {
    const o = {};
    if (style) o.style = style;
    if (notation) o.notation = notation;
    if (currency) o.currency = currency;
    if (display) o.currencyDisplay = display;
    return new Intl.NumberFormat(locale, o);
}

export function parts(locale, style, notation, currency, display, value) {
    const f = make(locale, style, notation, currency, display);
    return f.formatToParts(Number(value)).map((part) => part.type + ":" + part.value).join("|");
}

export function formatted(locale, style, notation, currency, display, value) {
    return make(locale, style, notation, currency, display).format(Number(value));
}

export function joined(locale, style, notation, currency, display, value) {
    const f = make(locale, style, notation, currency, display);
    const n = Number(value);
    const spans = f.formatToParts(n).map((part) => part.value).join("");
    return spans + "\n" + f.format(n);
}
"#;

#[derive(Debug)]
struct Case {
    locale: &'static str,
    style: &'static str,
    notation: &'static str,
    currency: &'static str,
    display: &'static str,
    value: &'static str,
    parts: &'static str,
    formatted: &'static str,
}

fn engine() -> IbexEngine {
    let blob = pack_base(&PackFilter {
        locales: Some(&[
            "en-US", "de-DE", "fr-FR", "ja-JP", "en-IN", "ar-EG", "zh-CN",
        ]),
        calendars: Some(&["gregory"]),
    })
    .expect("pack the case locales");
    IbexEngine::new(EngineConfig::default())
        .expect("engine")
        .with_fixed_now_ms(0)
        .with_intl_postcard(&blob)
        .expect("intl pack")
}

fn call(
    engine: &mut IbexEngine,
    module: &exact_js_api::CompiledModule,
    function: &str,
    case: &Case,
) -> String {
    let outcome = engine
        .call_stateless(
            module,
            function,
            &[
                Value::str(case.locale),
                Value::str(case.style),
                Value::str(case.notation),
                Value::str(case.currency),
                Value::str(case.display),
                Value::str(case.value),
            ],
            None,
        )
        .unwrap_or_else(|fault| panic!("{function} {case:?} failed: {fault}"));
    Value::from_bytes(&outcome.value_bytes)
        .expect("decode answer")
        .text()
        .to_string()
}

#[test]
fn number_format_to_parts_matches_node_for_every_style_and_notation() {
    let cases = [
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "1234.5",
            parts: "integer:1|group:,|integer:234|decimal:.|fraction:5",
            formatted: "1,234.5",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "-1.5",
            parts: "minusSign:-|integer:1|decimal:.|fraction:5",
            formatted: "-1.5",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "-0.05",
            parts: "minusSign:-|integer:0|decimal:.|fraction:05",
            formatted: "-0.05",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "0",
            parts: "integer:0",
            formatted: "0",
        },
        Case {
            locale: "en-US",
            style: "percent",
            notation: "",
            currency: "",
            display: "",
            value: "0.12",
            parts: "integer:12|percentSign:%",
            formatted: "12%",
        },
        Case {
            locale: "en-US",
            style: "percent",
            notation: "",
            currency: "",
            display: "",
            value: "-0.125",
            parts: "minusSign:-|integer:13|percentSign:%",
            formatted: "-13%",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "",
            currency: "USD",
            display: "",
            value: "1234.5",
            parts: "currency:$|integer:1|group:,|integer:234|decimal:.|fraction:50",
            formatted: "$1,234.50",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "",
            currency: "USD",
            display: "",
            value: "-1.5",
            parts: "minusSign:-|currency:$|integer:1|decimal:.|fraction:50",
            formatted: "-$1.50",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "",
            currency: "USD",
            display: "code",
            value: "1",
            parts: "currency:USD|literal:\u{a0}|integer:1|decimal:.|fraction:00",
            formatted: "USD\u{a0}1.00",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "",
            currency: "EUR",
            display: "",
            value: "1",
            parts: "currency:€|integer:1|decimal:.|fraction:00",
            formatted: "€1.00",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "1200",
            parts: "integer:1|decimal:.|fraction:2|compact:K",
            formatted: "1.2K",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "1200000",
            parts: "integer:1|decimal:.|fraction:2|compact:M",
            formatted: "1.2M",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "-1200000",
            parts: "minusSign:-|integer:1|decimal:.|fraction:2|compact:M",
            formatted: "-1.2M",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "98765",
            parts: "integer:99|compact:K",
            formatted: "99K",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "compact",
            currency: "USD",
            display: "",
            value: "1200000",
            parts: "currency:$|integer:1|decimal:.|fraction:2|compact:M",
            formatted: "$1.2M",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "NaN",
            parts: "nan:NaN",
            formatted: "NaN",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "Infinity",
            parts: "infinity:∞",
            formatted: "∞",
        },
        Case {
            locale: "en-US",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "-Infinity",
            parts: "minusSign:-|infinity:∞",
            formatted: "-∞",
        },
        Case {
            locale: "en-US",
            style: "currency",
            notation: "",
            currency: "USD",
            display: "",
            value: "NaN",
            parts: "currency:$|nan:NaN",
            formatted: "$NaN",
        },
        Case {
            locale: "de-DE",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "1234.5",
            parts: "integer:1|group:.|integer:234|decimal:,|fraction:5",
            formatted: "1.234,5",
        },
        Case {
            locale: "de-DE",
            style: "currency",
            notation: "",
            currency: "EUR",
            display: "",
            value: "1234.5",
            parts: "integer:1|group:.|integer:234|decimal:,|fraction:50|literal:\u{a0}|currency:€",
            formatted: "1.234,50\u{a0}€",
        },
        Case {
            locale: "de-DE",
            style: "currency",
            notation: "",
            currency: "EUR",
            display: "",
            value: "-1234.5",
            parts: "minusSign:-|integer:1|group:.|integer:234|decimal:,|fraction:50|literal:\u{a0}|currency:€",
            formatted: "-1.234,50\u{a0}€",
        },
        Case {
            locale: "de-DE",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "987654321",
            parts: "integer:988|literal:\u{a0}|compact:Mio.",
            formatted: "988\u{a0}Mio.",
        },
        Case {
            locale: "de-DE",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "98765",
            parts: "integer:98|group:.|integer:765",
            formatted: "98.765",
        },
        Case {
            locale: "de-DE",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "9876",
            parts: "integer:9876",
            formatted: "9876",
        },
        Case {
            locale: "de-DE",
            style: "percent",
            notation: "",
            currency: "",
            display: "",
            value: "0.12",
            parts: "integer:12|literal:\u{a0}|percentSign:%",
            formatted: "12\u{a0}%",
        },
        Case {
            locale: "ja-JP",
            style: "currency",
            notation: "",
            currency: "JPY",
            display: "",
            value: "1234",
            parts: "currency:￥|integer:1|group:,|integer:234",
            formatted: "￥1,234",
        },
        Case {
            locale: "fr-FR",
            style: "percent",
            notation: "",
            currency: "",
            display: "",
            value: "0.12",
            parts: "integer:12|literal:\u{a0}|percentSign:%",
            formatted: "12\u{a0}%",
        },
        Case {
            locale: "fr-FR",
            style: "currency",
            notation: "",
            currency: "EUR",
            display: "",
            value: "-1234.5",
            parts: "minusSign:-|integer:1|group:\u{202f}|integer:234|decimal:,|fraction:50|literal:\u{a0}|currency:€",
            formatted: "-1\u{202f}234,50\u{a0}€",
        },
        Case {
            locale: "en-IN",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "1234567",
            parts: "integer:12|group:,|integer:34|group:,|integer:567",
            formatted: "12,34,567",
        },
        Case {
            locale: "ar-EG",
            style: "",
            notation: "",
            currency: "",
            display: "",
            value: "1234.5",
            parts: "integer:١|group:٬|integer:٢٣٤|decimal:٫|fraction:٥",
            formatted: "١٬٢٣٤٫٥",
        },
        Case {
            locale: "zh-CN",
            style: "",
            notation: "compact",
            currency: "",
            display: "",
            value: "1200000",
            parts: "integer:120|compact:万",
            formatted: "120万",
        },
    ];
    let mut engine = engine();
    let module = compile_module("intl_parts.js", MODULE).expect("module compiles");
    for case in &cases {
        assert_eq!(
            call(&mut engine, &module, "formatted", case),
            case.formatted,
            "format for {case:?}"
        );
        assert_eq!(
            call(&mut engine, &module, "parts", case),
            case.parts,
            "formatToParts for {case:?}"
        );
        assert_eq!(
            call(&mut engine, &module, "joined", case),
            format!("{}\n{}", case.formatted, case.formatted),
            "the spans must join back into format for {case:?}"
        );
    }
}
