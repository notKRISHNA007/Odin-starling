//! Just enough JSON to read a waypoint pack. A crates.io parser would make
//! the launcher ask before compiling the mod.
use std::iter::Peekable;
use std::str::Chars;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|f| f.0 == key).map(|f| &f.1),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Json::Text(s) = self { Some(s) } else { None }
    }

    pub fn whole(&self) -> Option<i32> {
        match self {
            Json::Number(n) if n.fract() == 0.0 && n.abs() < 1e9 => Some(*n as i32),
            _ => None,
        }
    }
}

pub fn parse(text: &str) -> Option<Json> {
    // Some editors put a byte order mark first.
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let value = value(&mut chars, 0)?;
    skip(&mut chars);
    chars.next().is_none().then_some(value)
}

fn skip(c: &mut Peekable<Chars>) {
    while c.next_if(|c| c.is_whitespace()).is_some() {}
}

fn value(c: &mut Peekable<Chars>, depth: u8) -> Option<Json> {
    if depth > 32 {
        return None;
    }
    skip(c);
    match *c.peek()? {
        '"' => string(c).map(Json::Text),
        '[' => {
            let mut list = Vec::new();
            items(c, ']', |c| {
                list.push(value(c, depth + 1)?);
                Some(())
            })?;
            Some(Json::List(list))
        }
        '{' => {
            let mut fields = Vec::new();
            items(c, '}', |c| {
                skip(c);
                let key = string(c)?;
                skip(c);
                c.next_if_eq(&':')?;
                fields.push((key, value(c, depth + 1)?));
                Some(())
            })?;
            Some(Json::Object(fields))
        }
        _ => {
            let mut word = String::new();
            while let Some(ch) = c.next_if(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
                word.push(ch);
            }
            match word.as_str() {
                "null" => Some(Json::Null),
                "true" => Some(Json::Bool(true)),
                "false" => Some(Json::Bool(false)),
                _ => word.parse().ok().filter(|n: &f64| n.is_finite()).map(Json::Number),
            }
        }
    }
}

/// The comma separated parts of a list or object, brackets included.
fn items(c: &mut Peekable<Chars>, end: char, mut one: impl FnMut(&mut Peekable<Chars>) -> Option<()>) -> Option<()> {
    c.next();
    skip(c);
    if c.next_if_eq(&end).is_some() {
        return Some(());
    }
    loop {
        one(c)?;
        skip(c);
        match c.next()? {
            ',' => {}
            ch => return (ch == end).then_some(()),
        }
    }
}

fn string(c: &mut Peekable<Chars>) -> Option<String> {
    c.next_if_eq(&'"')?;
    let mut out = String::new();
    loop {
        match c.next()? {
            '"' => return Some(out),
            '\\' => match c.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' | 'f' => {}
                'u' => {
                    let mut code = 0;
                    for _ in 0..4 {
                        code = code * 16 + c.next()?.to_digit(16)?;
                    }
                    // Pairs for rare symbols are not worth handling in a label.
                    out.push(char::from_u32(code).unwrap_or('?'));
                }
                ch => out.push(ch),
            },
            ch => out.push(ch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_refuses() {
        let v = parse("\u{feff} {\"a\": [1, -2.5, true, null], \"b\": {\"c\": \"x\\n\\u00e9\\\"\"}, \"e\": []}\n").unwrap();
        assert_eq!(v.get("a"), Some(&Json::List(vec![Json::Number(1.0), Json::Number(-2.5), Json::Bool(true), Json::Null])));
        assert_eq!(v.get("b").and_then(|b| b.get("c")).and_then(Json::text), Some("x\né\""));
        for bad in ["", "{", "[1,]", "{\"a\" 1}", "[1] 2", "\"open", "nope", &"[".repeat(999)] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
