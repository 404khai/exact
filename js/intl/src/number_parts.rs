//! ICU4X annotates decimal digits and separators, but its compound formatters
//! interpolate them into unannotated patterns. Read the digits from a decimal
//! probe and keep each part a slice of the text produced by the actual formatter.

use crate::{NumberNotation, NumberOptions, NumberStyle};
use icu_decimal::{parts, DecimalFormatter};
use writeable::{Part, PartsWrite, Writeable};

/// One span of a formatted number and its ECMA-402 part type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberFormatPart {
    pub part_type: &'static str,
    pub value: String,
}

#[derive(Default)]
pub(crate) struct NumberSymbols {
    digits: String,
    group: String,
    minus_sign: String,
}

impl NumberSymbols {
    pub(crate) fn probe(formatter: &DecimalFormatter) -> Result<Self, String> {
        // Include every digit. Some numbering systems, such as hanidec,
        // use characters outside Unicode's numeric categories.
        let probe = fixed_decimal::Decimal::from(-1_234_567_890);
        let mut sink = SymbolProbe::default();
        formatter
            .format(&probe)
            .write_to_parts(&mut sink)
            .map_err(|e| format!("number symbols: {e}"))?;
        Ok(sink.symbols)
    }

    fn split_digits<'a>(&self, rendered: &'a str) -> (&'a str, &'a str, &'a str) {
        let mut digits = rendered
            .char_indices()
            .filter(|(_, c)| self.digits.contains(*c));
        let Some(first) = digits.next() else {
            // Some compact patterns omit the number altogether, as in "mille".
            return (rendered, "", "");
        };
        let (last, digit) = digits.next_back().unwrap_or(first);
        let end = last + digit.len_utf8();
        (
            &rendered[..first.0],
            &rendered[first.0..end],
            &rendered[end..],
        )
    }
}

pub(crate) fn number_parts(
    rendered: &str,
    symbols: &NumberSymbols,
    options: &NumberOptions,
    value: f64,
    compact_sample: Option<&str>,
) -> Vec<NumberFormatPart> {
    let (prefix, core, suffix) = if value.is_finite() {
        symbols.split_digits(rendered)
    } else {
        let token = if value.is_nan() { "NaN" } else { "∞" };
        let (before, after) = rendered
            .split_once(token)
            .expect("rendered non-finite token");
        (before, token, after)
    };
    let (outer_prefix, _, outer_suffix) = symbols.split_digits(compact_sample.unwrap_or_default());
    let style = match options.style {
        NumberStyle::Decimal => "literal",
        NumberStyle::Percent => "percentSign",
        NumberStyle::Currency { .. } => "currency",
    };
    let mut affixes = Affixes {
        style,
        compact: options.notation != NumberNotation::Standard,
        minus: (value.is_sign_negative() && !value.is_nan())
            .then_some(symbols.minus_sign.trim_matches(is_literal)),
    };
    let mut out = Vec::new();
    affixes.push_side(&mut out, prefix, outer_prefix);
    if value.is_finite() {
        push_digits(&mut out, core, symbols);
    } else {
        push(
            &mut out,
            if value.is_nan() { "nan" } else { "infinity" },
            core,
        );
    }
    affixes.push_side(&mut out, suffix, outer_suffix);
    out
}

struct Affixes<'a> {
    style: &'static str,
    compact: bool,
    minus: Option<&'a str>,
}

impl Affixes<'_> {
    fn push_side(&mut self, out: &mut Vec<NumberFormatPart>, text: &str, outer: &str) {
        let outer = outer.trim_matches(is_literal);
        if let Some(minus) = self.minus {
            // Percent patterns can select a different minus sign from the decimal pattern.
            for sign in [minus, "-", "−"] {
                if sign.is_empty() {
                    continue;
                }
                if let Some((before, after)) = text.split_once(sign) {
                    self.minus = None;
                    self.push_labels(out, before, outer);
                    push(out, "minusSign", sign);
                    self.push_labels(out, after, outer);
                    return;
                }
            }
        }
        self.push_labels(out, text, outer);
    }

    fn push_labels(&self, out: &mut Vec<NumberFormatPart>, text: &str, outer: &str) {
        if !outer.is_empty() {
            if let Some((before, after)) = text.split_once(outer) {
                push_label(out, before, "compact");
                push(out, self.style, outer);
                push_label(out, after, "compact");
                return;
            }
        }
        push_label(out, text, if self.compact { "compact" } else { self.style });
    }
}

fn push_digits(out: &mut Vec<NumberFormatPart>, mut core: &str, symbols: &NumberSymbols) {
    while let Some(at) = core.find(|c: char| !symbols.digits.contains(c)) {
        push(out, "integer", &core[..at]);
        let rest = &core[at..];
        let end = rest
            .find(|c: char| symbols.digits.contains(c))
            .expect("core ends in a digit");
        let separator = &rest[..end];
        core = &rest[end..];
        if separator != symbols.group {
            // Currency patterns can override the locale's decimal separator.
            push(out, "decimal", separator);
            push(out, "fraction", core);
            return;
        }
        push(out, "group", separator);
    }
    push(out, "integer", core);
}

// Direction marks surround signs and currency symbols in bidirectional text.
fn is_literal(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2066}'..='\u{2069}'
        )
}

fn push_label(out: &mut Vec<NumberFormatPart>, text: &str, kind: &'static str) {
    let rest = text.trim_start_matches(is_literal);
    let label = rest.trim_end_matches(is_literal);
    push(out, "literal", &text[..text.len() - rest.len()]);
    push(out, kind, label);
    push(out, "literal", &rest[label.len()..]);
}

fn push(out: &mut Vec<NumberFormatPart>, part_type: &'static str, value: &str) {
    if value.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.part_type == "literal" && part_type == "literal" {
            last.value.push_str(value);
            return;
        }
    }
    out.push(NumberFormatPart {
        part_type,
        value: value.to_owned(),
    });
}

#[derive(Default)]
struct SymbolProbe {
    current: Option<Part>,
    symbols: NumberSymbols,
}

impl core::fmt::Write for SymbolProbe {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        match self.current {
            Some(parts::INTEGER) => self.symbols.digits.push_str(text),
            Some(parts::GROUP) if self.symbols.group.is_empty() => {
                self.symbols.group.push_str(text)
            }
            Some(parts::MINUS_SIGN) => self.symbols.minus_sign.push_str(text),
            _ => {}
        }
        Ok(())
    }
}

impl PartsWrite for SymbolProbe {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CurrencyDisplay;

    #[test]
    fn group_separators_outside_the_digits_are_literals() {
        let symbols = NumberSymbols {
            digits: "0123456789".into(),
            group: "\u{202f}".into(),
            minus_sign: "-".into(),
        };
        let options = NumberOptions {
            notation: NumberNotation::CompactShort,
            style: NumberStyle::Currency {
                code: "EUR".into(),
                display: CurrencyDisplay::Symbol,
            },
            ..Default::default()
        };
        let text = "-1\u{202f}234,5\u{202f}Mio.\u{a0}€";
        let parts = number_parts(text, &symbols, &options, -1_234_500_000.0, Some("0\u{a0}€"));
        assert_eq!(
            parts
                .iter()
                .map(|p| (p.part_type, p.value.as_str()))
                .collect::<Vec<_>>(),
            [
                ("minusSign", "-"),
                ("integer", "1"),
                ("group", "\u{202f}"),
                ("integer", "234"),
                ("decimal", ","),
                ("fraction", "5"),
                ("literal", "\u{202f}"),
                ("compact", "Mio."),
                ("literal", "\u{a0}"),
                ("currency", "€"),
            ]
        );
    }
}
