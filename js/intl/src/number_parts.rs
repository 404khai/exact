//! ECMA-402 `formatToParts` spans for a formatted number.
//!
//! `icu4x` annotates parts on `DecimalFormatter` only; the compact, percent and currency
//! formatters interpolate a decimal into a locale pattern and return a bare `Writeable`. So the
//! rendered string is split at its digits and the affixes are classified with the locale's own
//! symbols, which keeps every span joinable back into what `format` returned.

use writeable::Part;

/// One span of a formatted number: its text and its ECMA-402 part type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberFormatPart {
    /// The ECMA-402 part type, such as `integer`, `group` or `currency`.
    pub part_type: &'static str,
    /// The span's text; joining every span gives exactly the formatted number.
    pub value: String,
}

/// The locale symbols a rendered number can carry around its digits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NumberSymbols {
    pub minus_sign: String,
    pub plus_sign: String,
    pub decimal: String,
    pub group: String,
}

/// What the rendered string can hold besides the digits.
pub(crate) struct PartContext<'a> {
    pub symbols: &'a NumberSymbols,
    /// A currency style contributes exactly one non-sign, non-percent affix.
    pub currency: bool,
    /// A compact notation scales the number into a suffix or prefix.
    pub compact: bool,
    /// The locale's percent sign when the style is a percent.
    pub percent_sign: Option<String>,
    /// `Some((rendered token, part type))` when the value is not finite.
    pub non_finite: Option<(&'static str, &'static str)>,
}

const INTEGER: &str = "integer";
const GROUP: &str = "group";
const DECIMAL: &str = "decimal";
const FRACTION: &str = "fraction";
const MINUS_SIGN: &str = "minusSign";
const PLUS_SIGN: &str = "plusSign";
const CURRENCY: &str = "currency";
const PERCENT_SIGN: &str = "percentSign";
const COMPACT: &str = "compact";
const LITERAL: &str = "literal";

fn part(part_type: &'static str, value: &str) -> NumberFormatPart {
    NumberFormatPart {
        part_type,
        value: value.to_string(),
    }
}

pub(crate) fn number_parts(rendered: &str, ctx: &PartContext<'_>) -> Vec<NumberFormatPart> {
    let (prefix, core, suffix, core_type) = split_core(rendered, ctx);
    let prefix = tokenize(prefix, ctx);
    let suffix = tokenize(suffix, ctx);
    // A currency pattern wraps the number, so the currency is the affix nearest the outside:
    // the first of the prefix when it carries one, else the last of the suffix. A compact
    // notation nested inside it keeps its own affix.
    let currency_side = if ctx.currency && prefix.iter().any(is_affix) {
        Some(Side::Prefix)
    } else if ctx.currency && suffix.iter().any(is_affix) {
        Some(Side::Suffix)
    } else {
        None
    };
    let mut parts = Vec::new();
    push_affix(&mut parts, prefix, Side::Prefix, currency_side, ctx);
    match core_type {
        Some(part_type) => parts.push(part(part_type, core)),
        None => push_digits(&mut parts, core, ctx.symbols),
    }
    push_affix(&mut parts, suffix, Side::Suffix, currency_side, ctx);
    parts
}

fn is_affix(segment: &Segment) -> bool {
    matches!(segment, Segment::Affix(_))
}

/// Split the rendered number into the text before the digits, the digits, the text after them,
/// and, for a non-finite value, the part type of the token that stands in for the digits.
fn split_core<'a>(
    rendered: &'a str,
    ctx: &PartContext<'_>,
) -> (&'a str, &'a str, &'a str, Option<&'static str>) {
    if let Some((token, part_type)) = ctx.non_finite {
        return match rendered.find(token) {
            Some(at) => (
                &rendered[..at],
                &rendered[at..at + token.len()],
                &rendered[at + token.len()..],
                Some(part_type),
            ),
            None => (rendered, "", "", None),
        };
    }
    let Some(start) = rendered
        .char_indices()
        .find(|&(_, ch)| ch.is_numeric())
        .map(|(at, _)| at)
    else {
        return (rendered, "", "", None);
    };
    let (decimal, group) = (&ctx.symbols.decimal, &ctx.symbols.group);
    let mut at = start;
    // `end` follows the last digit, so a separator that turns out to open an affix
    // (`"1,2 Mio."`, whose space is the locale's group separator) is not absorbed.
    let mut end = start;
    while at < rendered.len() {
        let rest = &rendered[at..];
        let ch = rest.chars().next().expect("split at a char boundary");
        if ch.is_numeric() {
            at += ch.len_utf8();
            end = at;
        } else if !decimal.is_empty() && rest.starts_with(decimal.as_str()) {
            at += decimal.len();
        } else if !group.is_empty() && rest.starts_with(group.as_str()) {
            at += group.len();
        } else {
            break;
        }
    }
    (
        &rendered[..start],
        &rendered[start..end],
        &rendered[end..],
        None,
    )
}

fn push_digits(out: &mut Vec<NumberFormatPart>, core: &str, symbols: &NumberSymbols) {
    let (integer, fraction) = if symbols.decimal.is_empty() {
        (core, None)
    } else {
        match core.rfind(symbols.decimal.as_str()) {
            Some(at) => (&core[..at], Some(&core[at + symbols.decimal.len()..])),
            None => (core, None),
        }
    };
    if !symbols.group.is_empty() && integer.contains(symbols.group.as_str()) {
        for (index, chunk) in integer.split(symbols.group.as_str()).enumerate() {
            if index > 0 {
                out.push(part(GROUP, &symbols.group));
            }
            if !chunk.is_empty() {
                out.push(part(INTEGER, chunk));
            }
        }
    } else if !integer.is_empty() {
        out.push(part(INTEGER, integer));
    }
    if let Some(fraction) = fraction.filter(|f| !f.is_empty()) {
        out.push(part(DECIMAL, &symbols.decimal));
        out.push(part(FRACTION, fraction));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Prefix,
    Suffix,
}

enum Segment {
    Literal(String),
    Sign(&'static str, String),
    Percent(String),
    Affix(String),
}

fn push_affix(
    out: &mut Vec<NumberFormatPart>,
    segments: Vec<Segment>,
    side: Side,
    currency_side: Option<Side>,
    ctx: &PartContext<'_>,
) {
    let currency_at = if currency_side == Some(side) {
        match side {
            Side::Prefix => segments.iter().position(is_affix),
            Side::Suffix => segments.iter().rposition(is_affix),
        }
    } else {
        None
    };
    for (index, segment) in segments.into_iter().enumerate() {
        let (part_type, value) = match segment {
            Segment::Literal(value) => (LITERAL, value),
            Segment::Sign(part_type, value) => (part_type, value),
            Segment::Percent(value) => (PERCENT_SIGN, value),
            Segment::Affix(value) if Some(index) == currency_at => (CURRENCY, value),
            Segment::Affix(value) if ctx.compact => (COMPACT, value),
            Segment::Affix(value) => (LITERAL, value),
        };
        match out.last_mut() {
            Some(last) if last.part_type == part_type && part_type == LITERAL => {
                last.value.push_str(&value)
            }
            _ => out.push(part(part_type, &value)),
        }
    }
}

fn tokenize(text: &str, ctx: &PartContext<'_>) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let ch = rest.chars().next().expect("split at a char boundary");
        if ch.is_whitespace() {
            let len = rest.len() - rest.trim_start().len();
            segments.push(Segment::Literal(rest[..len].to_string()));
            at += len;
            continue;
        }
        if let Some(len) = literal_len(rest, &ctx.symbols.minus_sign) {
            segments.push(Segment::Sign(MINUS_SIGN, rest[..len].to_string()));
            at += len;
            continue;
        }
        if let Some(len) = literal_len(rest, &ctx.symbols.plus_sign) {
            segments.push(Segment::Sign(PLUS_SIGN, rest[..len].to_string()));
            at += len;
            continue;
        }
        if let Some(percent_sign) = ctx.percent_sign.as_deref() {
            if let Some(len) = literal_len(rest, percent_sign) {
                segments.push(Segment::Percent(rest[..len].to_string()));
                at += len;
                continue;
            }
        }
        let mut len = ch.len_utf8();
        while let Some(next) = text[at + len..].chars().next() {
            if next.is_whitespace() || starts_known(&text[at + len..], ctx) {
                break;
            }
            len += next.len_utf8();
        }
        segments.push(Segment::Affix(text[at..at + len].to_string()));
        at += len;
    }
    segments
}

fn starts_known(rest: &str, ctx: &PartContext<'_>) -> bool {
    literal_len(rest, &ctx.symbols.minus_sign).is_some()
        || literal_len(rest, &ctx.symbols.plus_sign).is_some()
        || ctx
            .percent_sign
            .as_deref()
            .is_some_and(|sign| literal_len(rest, sign).is_some())
}

fn literal_len(rest: &str, literal: &str) -> Option<usize> {
    (!literal.is_empty() && rest.starts_with(literal)).then_some(literal.len())
}

/// Collects the number symbols from one probe render, through the parts `icu4x` does annotate.
#[derive(Default)]
pub(crate) struct SymbolProbe {
    current: Option<Part>,
    symbols: NumberSymbols,
}

impl core::fmt::Write for SymbolProbe {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let Some(current) = self.current else {
            return Ok(());
        };
        let slot = if current == icu_decimal::parts::MINUS_SIGN {
            &mut self.symbols.minus_sign
        } else if current == icu_decimal::parts::PLUS_SIGN {
            &mut self.symbols.plus_sign
        } else if current == icu_decimal::parts::DECIMAL {
            &mut self.symbols.decimal
        } else if current == icu_decimal::parts::GROUP {
            &mut self.symbols.group
        } else {
            return Ok(());
        };
        // A number repeats its separators; only the first write is the symbol itself.
        if slot.is_empty() {
            slot.push_str(text);
        }
        Ok(())
    }
}

impl writeable::PartsWrite for SymbolProbe {
    type SubPartsWrite = Self;

    fn with_part(
        &mut self,
        part: Part,
        mut write: impl FnMut(&mut Self::SubPartsWrite) -> core::fmt::Result,
    ) -> core::fmt::Result {
        let previous = self.current.replace(part);
        let result = write(self);
        self.current = previous;
        result
    }
}

impl SymbolProbe {
    /// The probed symbols, or `None` when the probe was rendered without a numbering system
    /// that carries a decimal or grouping separator.
    pub(crate) fn finish(self) -> Option<NumberSymbols> {
        let symbols = self.symbols;
        (!symbols.decimal.is_empty() && !symbols.group.is_empty()).then_some(symbols)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols() -> NumberSymbols {
        NumberSymbols {
            minus_sign: "-".into(),
            plus_sign: "+".into(),
            decimal: ".".into(),
            group: ",".into(),
        }
    }

    fn kinds(parts: &[NumberFormatPart]) -> Vec<(&'static str, &str)> {
        parts
            .iter()
            .map(|p| (p.part_type, p.value.as_str()))
            .collect()
    }

    fn split(
        rendered: &str,
        currency: bool,
        compact: bool,
        percent_sign: Option<&str>,
    ) -> Vec<NumberFormatPart> {
        split_with(&symbols(), rendered, currency, compact, percent_sign)
    }

    fn split_with(
        symbols: &NumberSymbols,
        rendered: &str,
        currency: bool,
        compact: bool,
        percent_sign: Option<&str>,
    ) -> Vec<NumberFormatPart> {
        let ctx = PartContext {
            symbols,
            currency,
            compact,
            percent_sign: percent_sign.map(str::to_string),
            non_finite: None,
        };
        number_parts(rendered, &ctx)
    }

    #[test]
    fn grouped_integer_and_fraction_split_at_the_locale_separators() {
        assert_eq!(
            kinds(&split("1,234.5", false, false, None)),
            [
                ("integer", "1"),
                ("group", ","),
                ("integer", "234"),
                ("decimal", "."),
                ("fraction", "5"),
            ]
        );
        assert_eq!(
            kinds(&split("-1.5", false, false, None)),
            [
                ("minusSign", "-"),
                ("integer", "1"),
                ("decimal", "."),
                ("fraction", "5"),
            ]
        );
        assert_eq!(kinds(&split("0", false, false, None)), [("integer", "0")]);
    }

    #[test]
    fn percent_affix_is_the_percent_sign_only_and_its_space_stays_literal() {
        assert_eq!(
            kinds(&split("12%", false, false, Some("%"))),
            [("integer", "12"), ("percentSign", "%")]
        );
        assert_eq!(
            kinds(&split("-13%", false, false, Some("%"))),
            [("minusSign", "-"), ("integer", "13"), ("percentSign", "%")]
        );
        assert_eq!(
            kinds(&split("12\u{a0}%", false, false, Some("%"))),
            [
                ("integer", "12"),
                ("literal", "\u{a0}"),
                ("percentSign", "%"),
            ]
        );
    }

    #[test]
    fn currency_affix_is_marked_around_the_digits_and_its_space_stays_literal() {
        assert_eq!(
            kinds(&split("$1,234.50", true, false, None)),
            [
                ("currency", "$"),
                ("integer", "1"),
                ("group", ","),
                ("integer", "234"),
                ("decimal", "."),
                ("fraction", "50"),
            ]
        );
        assert_eq!(
            kinds(&split("-$1.50", true, false, None)),
            [
                ("minusSign", "-"),
                ("currency", "$"),
                ("integer", "1"),
                ("decimal", "."),
                ("fraction", "50"),
            ]
        );
        assert_eq!(
            kinds(&split("USD\u{a0}1.00", true, false, None)),
            [
                ("currency", "USD"),
                ("literal", "\u{a0}"),
                ("integer", "1"),
                ("decimal", "."),
                ("fraction", "00"),
            ]
        );
        let german = NumberSymbols {
            minus_sign: "-".into(),
            plus_sign: "+".into(),
            decimal: ",".into(),
            group: ".".into(),
        };
        assert_eq!(
            kinds(&split_with(&german, "1.234,50\u{a0}€", true, false, None)),
            [
                ("integer", "1"),
                ("group", "."),
                ("integer", "234"),
                ("decimal", ","),
                ("fraction", "50"),
                ("literal", "\u{a0}"),
                ("currency", "€"),
            ]
        );
    }

    #[test]
    fn compact_suffix_is_marked_and_its_space_stays_literal() {
        assert_eq!(
            kinds(&split("1.2K", false, true, None)),
            [
                ("integer", "1"),
                ("decimal", "."),
                ("fraction", "2"),
                ("compact", "K"),
            ]
        );
        let german = NumberSymbols {
            minus_sign: "-".into(),
            plus_sign: "+".into(),
            decimal: ",".into(),
            group: ".".into(),
        };
        assert_eq!(
            kinds(&split_with(&german, "1,2\u{a0}Tausend", false, true, None)),
            [
                ("integer", "1"),
                ("decimal", ","),
                ("fraction", "2"),
                ("literal", "\u{a0}"),
                ("compact", "Tausend"),
            ]
        );
        assert_eq!(
            kinds(&split("$1.2M", true, true, None)),
            [
                ("currency", "$"),
                ("integer", "1"),
                ("decimal", "."),
                ("fraction", "2"),
                ("compact", "M"),
            ]
        );
        assert_eq!(
            kinds(&split_with(
                &german,
                "1,2\u{a0}Mio.\u{a0}€",
                true,
                true,
                None
            )),
            [
                ("integer", "1"),
                ("decimal", ","),
                ("fraction", "2"),
                ("literal", "\u{a0}"),
                ("compact", "Mio."),
                ("literal", "\u{a0}"),
                ("currency", "€"),
            ]
        );
    }

    #[test]
    fn a_group_separator_that_also_spaces_a_compact_suffix_ends_the_digits() {
        // `fr` groups with U+202F, the same character its compact patterns use before the unit.
        let symbols = NumberSymbols {
            minus_sign: "-".into(),
            plus_sign: "+".into(),
            decimal: ",".into(),
            group: "\u{202f}".into(),
        };
        let ctx = PartContext {
            symbols: &symbols,
            currency: false,
            compact: true,
            percent_sign: None,
            non_finite: None,
        };
        assert_eq!(
            kinds(&number_parts("1\u{202f}234\u{202f}k", &ctx)),
            [
                ("integer", "1"),
                ("group", "\u{202f}"),
                ("integer", "234"),
                ("literal", "\u{202f}"),
                ("compact", "k"),
            ]
        );
    }

    #[test]
    fn non_finite_tokens_carry_their_own_part_while_the_affixes_do_not() {
        let symbols = symbols();
        let ctx = PartContext {
            symbols: &symbols,
            currency: true,
            compact: false,
            percent_sign: None,
            non_finite: Some(("∞", "infinity")),
        };
        assert_eq!(
            kinds(&number_parts("-$∞", &ctx)),
            [("minusSign", "-"), ("currency", "$"), ("infinity", "∞"),]
        );
        let ctx = PartContext {
            symbols: &symbols,
            currency: false,
            compact: false,
            percent_sign: None,
            non_finite: Some(("NaN", "nan")),
        };
        assert_eq!(kinds(&number_parts("NaN", &ctx)), [("nan", "NaN")]);
    }

    #[test]
    fn every_split_joins_back_into_the_rendered_number() {
        let german = NumberSymbols {
            minus_sign: "-".into(),
            plus_sign: "+".into(),
            decimal: ",".into(),
            group: ".".into(),
        };
        for (symbols, rendered, currency, compact) in [
            (symbols(), "1,234.5", false, false),
            (symbols(), "-$1.50", true, false),
            (german.clone(), "1.234,50\u{a0}€", true, false),
            (german, "1,2\u{a0}Mio.\u{a0}€", true, true),
            (symbols(), "12\u{a0}%", false, false),
            (symbols(), "-$∞", true, false),
        ] {
            let parts = split_with(&symbols, rendered, currency, compact, Some("%"));
            let joined: String = parts.iter().map(|p| p.value.as_str()).collect();
            assert_eq!(joined, rendered, "{rendered}");
        }
    }
}
