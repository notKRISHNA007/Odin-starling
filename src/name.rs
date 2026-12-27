//! Port of Odin's `CustomNameReplacer`, for the player's own name only and
//! only on this screen: chat, the action bar and the own name tag.
use mod_api::{Text, text::TextContent};

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `line` with every whole word `from` replaced, or `None` when there is none.
/// `§x` codes are not part of words.
pub fn replace(line: &str, from: &str, to: &str) -> Option<String> {
    // An empty new name would delete the old one.
    if from.is_empty() || to.is_empty() || !line.contains(from) {
        return None;
    }
    let (mut out, mut done, mut start) = (String::new(), 0, None);
    let mut chars = line.char_indices();
    loop {
        let next = chars.next();
        match next {
            Some((i, c)) if word(c) => {
                start.get_or_insert(i);
                continue;
            }
            _ => {}
        }
        let end = next.map_or(line.len(), |(i, _)| i);
        if let Some(s) = start.take() {
            if &line[s..end] == from {
                out.push_str(&line[done..s]);
                out.push_str(to);
                done = end;
            }
        }
        match next {
            Some((_, '§')) => {
                chars.next();
            }
            Some(_) => {}
            None => break,
        }
    }
    (done > 0).then(|| out + &line[done..])
}

/// Runs `edit` over every literal part of `text`.
pub fn edit_literals(text: &mut Text, edit: &impl Fn(&str) -> Option<String>) {
    if let TextContent::Literal(s) = &mut text.content {
        if let Some(new) = edit(s) {
            *s = new;
        }
    }
    for child in &mut text.children {
        edit_literals(child, edit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_whole_words_only() {
        let go = |line| replace(line, "Kris", "§6Boss§r");
        assert_eq!(go("§b[MVP] §aKris§f: hi Kris").as_deref(), Some("§b[MVP] §a§6Boss§r§f: hi §6Boss§r"));
        assert_eq!(go("Krisna Kris_ xKris"), None);
        assert_eq!(go("nobody"), None);
        assert_eq!(replace("Kris", "", "x"), None);
        // Switched on before /odin name: the name must stay.
        assert_eq!(replace("Kris: hi", "Kris", ""), None);
        let mut text = Text::literal("Kris ").append(Text::literal("joined Kris"));
        edit_literals(&mut text, &|s| replace(s, "Kris", "Me"));
        assert_eq!(crate::text::raw(&text), "Me joined Me");
    }
}
