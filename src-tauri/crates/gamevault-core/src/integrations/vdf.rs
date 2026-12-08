//! Minimal reader for Valve's KeyValues text format (`.vdf`, `.acf`).
//! Supports quoted keys/values, nested blocks, escapes and `//` comments.

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Case-insensitive child lookup.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Vdf::Str(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(items) => items,
            Vdf::Str(_) => &[],
        }
    }
}

#[derive(Debug, PartialEq)]
enum Token {
    Str(String),
    Open,
    Close,
}

fn tokenize(input: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut s = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            other => s.push(other),
                        },
                        other => s.push(other),
                    }
                }
                out.push(Token::Str(s));
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            // Unquoted tokens (rare) – read until whitespace or brace.
            c => {
                let mut s = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    s.push(n);
                    chars.next();
                }
                out.push(Token::Str(s));
            }
        }
    }
    Some(out)
}

fn parse_map(tokens: &[Token], pos: &mut usize, nested: bool) -> Option<Vdf> {
    let mut items = Vec::new();
    loop {
        match tokens.get(*pos) {
            None => return if nested { None } else { Some(Vdf::Map(items)) },
            Some(Token::Close) => {
                *pos += 1;
                return if nested { Some(Vdf::Map(items)) } else { None };
            }
            Some(Token::Open) => return None,
            Some(Token::Str(key)) => {
                *pos += 1;
                match tokens.get(*pos)? {
                    Token::Str(v) => {
                        items.push((key.clone(), Vdf::Str(v.clone())));
                        *pos += 1;
                    }
                    Token::Open => {
                        *pos += 1;
                        let child = parse_map(tokens, pos, true)?;
                        items.push((key.clone(), child));
                    }
                    Token::Close => return None,
                }
            }
        }
    }
}

/// Parses a whole document. Returns `None` for malformed input.
pub fn parse(input: &str) -> Option<Vdf> {
    let tokens = tokenize(input)?;
    let mut pos = 0;
    parse_map(&tokens, &mut pos, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders() {
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"C:\\Program Files (x86)\\Steam"
        "apps" { "228980" "123" }
    }
    // second library
    "1"
    {
        "path"		"D:\\SteamLibrary"
    }
}"#;
        let doc = parse(text).unwrap();
        let lf = doc.get("LibraryFolders").unwrap();
        let paths: Vec<_> = lf
            .entries()
            .iter()
            .filter_map(|(_, v)| v.str("path"))
            .collect();
        assert_eq!(
            paths,
            vec![r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]
        );
    }

    #[test]
    fn rejects_broken_documents() {
        assert!(parse(r#""a" { "b" "c" "#).is_none());
        assert!(parse(r#""a" "unterminated"#).is_none());
        assert!(parse("}").is_none());
    }
}
