//! Wasm adapter for the inert reader and the optional source editor.
use std::cell::RefCell;
thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
#[no_mangle]
pub extern "C" fn prepare(size: usize) -> *mut u8 {
    if size > if cfg!(editor) { 131072 } else { 16384 } {
        return std::ptr::null_mut();
    }
    INPUT.with_borrow_mut(|input| {
        input.resize(size, 0);
        input.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn parse() -> *const u8 {
    OUTPUT.with_borrow_mut(|out| {
        INPUT.with_borrow(|input| {
            out.clear();
            let Ok(text) = std::str::from_utf8(input) else {
                return std::ptr::null();
            };
            if text.contains('[') && !exact_markdown::style(text, None).links.is_empty() {
                return std::ptr::null();
            }
            let pieces = exact_markdown::pieces(text);
            if pieces.len() > 512
                || pieces.iter().any(|p| {
                    !p.href.is_empty() || p.atom.is_some() || p.role == exact_markdown::Role::Link
                })
            {
                return std::ptr::null();
            }
            for p in pieces {
                out.push(p.italic as u8 | (p.mono as u8) << 1 | (p.strike as u8) << 2);
                out.extend_from_slice(&p.weight.to_le_bytes());
                out.extend_from_slice(&p.scale.to_le_bytes());
                out.extend_from_slice(&(p.text.len() as u32).to_le_bytes());
                #[cfg(editor)]
                {
                    out.extend_from_slice(&p.source.map_or(u32::MAX, |r| r.start).to_le_bytes());
                    out.extend_from_slice(&p.source.map_or(u32::MAX, |r| r.end).to_le_bytes());
                }
                out.extend_from_slice(p.text.as_bytes());
            }
            out.as_ptr()
        })
    })
}
#[no_mangle]
pub extern "C" fn size() -> usize {
    OUTPUT.with_borrow(Vec::len)
}

// The input buffer holds source, command and argument in UTF-8. Selection
// and replacement offsets use the browser's UTF-16 units.
#[cfg(editor)]
#[no_mangle]
pub extern "C" fn edit(start: u32, end: u32, split: usize, argument: usize) -> *const u8 {
    INPUT.with_borrow(|bytes| {
        let Ok(data) = std::str::from_utf8(bytes) else {
            return std::ptr::null();
        };
        let (Some(source), Some(name), Some(arg)) = (
            data.get(..split),
            data.get(split..argument),
            data.get(argument..),
        ) else {
            return std::ptr::null();
        };
        let range = exact_markdown::Range { start, end };
        let result = if name.is_empty() {
            exact_markdown::wire::selection(source, range)
        } else {
            exact_markdown::wire::edit(source, range, name, arg)
        };
        OUTPUT.with_borrow_mut(|out| {
            *out = result.into_bytes();
            out.as_ptr()
        })
    })
}
