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
    let coloured = to.split('§').skip(1).any(|code| code.starts_with(|c: char| c.is_ascii_hexdigit()));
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
                if coloured {
                    out.push_str(&style_before(&line[..s]));
                }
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

/// The codes in force after `head`: its last colour with the bold and other
/// styles set since, or `§r` for none.
fn style_before(head: &str) -> String {
    let (mut colour, mut styles) = ('r', String::new());
    for code in head.split('§').skip(1).filter_map(|part| part.chars().next()) {
        match code.to_ascii_lowercase() {
            c @ ('0'..='9' | 'a'..='f' | 'r') => {
                colour = c;
                styles.clear();
            }
            c @ 'k'..='o' => {
                styles.push('§');
                styles.push(c);
            }
            _ => {}
        }
    }
    format!("§{colour}{styles}")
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
    fn a_coloured_name_does_not_colour_the_rest() {
        let go = |line, to| replace(line, "Kris", to).unwrap();
        assert_eq!(go("§bKris hi", "§6Boss"), "§b§6Boss§b hi");
        assert_eq!(go("Kris hi", "§6Boss"), "§6Boss§r hi");
        assert_eq!(go("§c§lx §b§l§nKris hi", "§6Boss"), "§c§lx §b§l§n§6Boss§b§l§n hi");
        assert_eq!(go("§b§r§lKris hi", "§6Boss"), "§b§r§l§6Boss§r§l hi");
        // A name without a colour leaves the line's own.
        assert_eq!(go("§bKris hi", "Boss"), "§bBoss hi");
    }

    #[test]
    fn replaces_whole_words_only() {
        let go = |line| replace(line, "Kris", "§6Boss§r");
        assert_eq!(go("§b[MVP] §aKris§f: hi Kris").as_deref(), Some("§b[MVP] §a§6Boss§r§a§f: hi §6Boss§r§f"));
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
