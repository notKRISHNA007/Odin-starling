//! Hypixel text helpers.
use mod_api::{Text, text::TextContent};

/// Removes `§x` formatting codes.
pub fn strip_codes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// A component and its children as one string (codes not stripped).
pub fn raw(text: &Text) -> String {
    let mut out = String::new();
    push(text, &mut out);
    out
}

fn push(text: &Text, out: &mut String) {
    match &text.content {
        TextContent::Literal(s) => out.push_str(s),
        TextContent::Translatable { fallback: Some(s), .. } => out.push_str(s),
        _ => {}
    }
    for child in &text.children {
        push(child, out);
    }
}

/// Shows private-use glyphs as `<E067>` so `/odin where` can report them.
pub fn visible(s: &str) -> String {
    s.chars()
        .map(|c| {
            if ('\u{E000}'..='\u{F8FF}').contains(&c) {
                format!("<{:04X}>", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// "1,234" to 1234.
pub fn number(s: &str) -> Option<u64> {
    s.replace(',', "").parse().ok()
}
