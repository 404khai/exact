//! Sheet heights shared by Contract and native plan admission.

/// Whether `word` is one of a `navigationDetent`'s heights: `large`,
/// `medium`, `fit-content`, a positive point height, or a percentage above
/// 0% and at most 100%.
pub fn detent_word(word: &str) -> bool {
    matches!(word, "large" | "medium" | "fit-content")
        || word.parse::<f64>().is_ok_and(|h| h.is_finite() && h > 0.0)
        || word.strip_suffix('%').is_some_and(|p| {
            p.parse::<f64>()
                .is_ok_and(|p| p.is_finite() && p > 0.0 && p <= 100.0)
        })
}

/// The first of a `navigationDetent`'s valid words that is not taller than
/// the one before it on every screen (LLP 1075.003 §9.13): UIKit takes
/// detents from shortest to tallest. A point height and a share of the
/// sheet's maximum (`medium`, which is half, or a percentage) cross on some
/// screen, so the words before `large` are of one kind and ascend; `large`,
/// the maximum, goes last, and `100%` is `large` (the same height, so one
/// of them only). `fit-content` has its own rule.
pub fn detent_out_of_order<'a>(words: &[&'a str]) -> Option<&'a str> {
    let mut last: Option<(bool, f64)> = None;
    let mut large = false;
    for word in words {
        if large {
            return Some(word);
        }
        let (share, height) = match *word {
            "large" => {
                large = true;
                continue;
            }
            "fit-content" => continue,
            "medium" => (true, 50.0),
            w => match w.strip_suffix('%') {
                Some(p) => {
                    let p: f64 = p.parse().ok()?;
                    if p >= 100.0 {
                        large = true;
                        continue;
                    }
                    (true, p)
                }
                None => (false, w.parse().ok()?),
            },
        };
        if last.is_some_and(|(kind, before)| kind != share || height <= before) {
            return Some(word);
        }
        last = Some((share, height));
    }
    None
}

/// Check a complete list, including the empty (unspecified) list.
pub fn validate(value: &str) -> Result<(), Error<'_>> {
    let words: alloc::vec::Vec<_> = value.split(' ').filter(|w| !w.is_empty()).collect();
    if let Some(word) = words.iter().copied().find(|w| !detent_word(w)) {
        return Err(Error::Word(word));
    }
    if words.contains(&"fit-content")
        && !matches!(words[..], ["fit-content"] | ["fit-content", "large"])
    {
        return Err(Error::Fit);
    }
    if let Some(word) = detent_out_of_order(&words) {
        return Err(Error::Order(word));
    }
    Ok(())
}

/// Why a sheet height list cannot be presented.
pub enum Error<'a> {
    /// An unknown height.
    Word(&'a str),
    /// The content height can only be followed by the maximum.
    Fit,
    /// This height need not exceed the previous one.
    Order(&'a str),
}
