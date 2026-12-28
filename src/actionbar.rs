//! Port of Odin's `PlayerDisplay` action bar hiding: cuts health, mana,
//! overflow mana, defense and vitality out of the line and keeps everything else.

/// Icons, the word that may follow, and whether the number is `a/b`.
const STATS: [(&[char], &str, bool); 5] = [
    (&['\u{E010}', '❤'], "", true),
    (&['\u{E003}', '✎'], " Mana", true),
    (&['\u{E017}', 'ʬ'], "", false),
    (&['\u{E008}', '❈'], " Defense", false),
    (&['\u{E028}', '♨'], "", true),
];

/// Where the number before the icon at `end` starts, `§x` codes included.
fn number_start(line: &[char], end: usize, pair: bool) -> Option<usize> {
    let (mut at, mut digit, mut slash) = (end, false, false);
    loop {
        if at >= 2 && line[at - 2] == '§' {
            at -= 2;
            continue;
        }
        let Some(&c) = at.checked_sub(1).and_then(|i| line.get(i)) else { break };
        match c {
            '0'..='9' => digit = true,
            '/' => slash = true,
            ',' | '.' => {}
            _ => break,
        }
        at -= 1;
    }
    (digit && (slash || !pair)).then_some(at)
}

/// The end of `word` if it follows `from`, colour codes allowed between.
fn after(line: &[char], from: usize, word: &str) -> usize {
    let mut at = from;
    for c in word.chars() {
        while line.get(at) == Some(&'§') {
            at += 2;
        }
        if line.get(at) != Some(&c) {
            return from;
        }
        at += 1;
    }
    at
}

/// The line without the stats. Empty when nothing visible is left.
pub fn strip(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut keep = vec![true; chars.len()];
    for (end, c) in chars.iter().enumerate() {
        let Some((_, word, pair)) = STATS.iter().find(|s| s.0.contains(c)) else { continue };
        let Some(start) = number_start(&chars, end, *pair) else { continue };
        keep[start..after(&chars, end + 1, word)].fill(false);
    }
    if keep.iter().all(|k| *k) {
        return line.into();
    }
    let out: String = chars.iter().zip(keep).filter_map(|(c, k)| k.then_some(*c)).collect();
    if crate::text::strip_codes(&out).trim().is_empty() { String::new() } else { out.trim().into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_stats_and_keeps_the_rest() {
        let line = "§c1,234/2,000\u{E010}     §a500§a\u{E008} Defense     §b100/300\u{E003} Mana §3200\u{E017}";
        assert_eq!(strip(line), "");
        let line = "§c2000/2000❤     §73/7 Secrets     §b90/100✎ Mana";
        assert_eq!(strip(line), "§73/7 Secrets");
        let line = "§b-50 Mana (§6Instant Transmission§b)     §3+10 Farming (1,000/2,000)";
        assert_eq!(strip(line), line);
        assert_eq!(strip("§c100/100❤     §412.5/100§4♨"), "");
        assert_eq!(strip("§412.5/100\u{E028}     §73/7 Secrets"), "§73/7 Secrets");
        // A healing number without a maximum is not the health stat.
        assert_eq!(strip("+5❤"), "+5❤");
        assert_eq!(strip("❤ \u{E008}"), "❤ \u{E008}");
    }
}
