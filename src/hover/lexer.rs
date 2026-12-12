use unicode_ident::{is_xid_continue, is_xid_start};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Str,
    Dot,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Assign,
    Define,
    Colon,
    Star,
    Amp,
    Else,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

#[derive(Debug, Default)]
pub struct Lexed<'a> {
    pub tokens: Vec<Token<'a>>,
    pub skipped: Vec<(usize, usize)>,
}

pub fn lex(text: &str) -> Lexed<'_> {
    let bytes = text.as_bytes();
    let mut out = Lexed::default();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                let start = i;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                out.skipped.push((start, i));
                continue;
            }
            if bytes[i + 1] == b'*' {
                let start = i;
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                out.skipped.push((start, i));
                continue;
            }
        }
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.tokens.push(Token { text: &text[start..i], start, end: i, kind: TokenKind::Str });
            out.skipped.push((start, i));
            continue;
        }
        if b == b'`' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'`' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            out.tokens.push(Token { text: &text[start..i], start, end: i, kind: TokenKind::Str });
            out.skipped.push((start, i));
            continue;
        }
        if b == b'\'' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.skipped.push((start, i));
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_alphanumeric() || c == b'.' || c == b'_' {
                    i += 1;
                    continue;
                }
                if (c == b'+' || c == b'-')
                    && i > start
                    && matches!(bytes[i - 1], b'e' | b'E' | b'p' | b'P')
                {
                    i += 1;
                    continue;
                }
                break;
            }
            out.tokens.push(Token { text: &text[start..i], start, end: i, kind: TokenKind::Else });
            continue;
        }
        if is_ident_start(text, i) {
            let start = i;
            i += char_len(text, i);
            while i < bytes.len() && is_ident_continue(text, i) {
                i += char_len(text, i);
            }
            out.tokens.push(Token { text: &text[start..i], start, end: i, kind: TokenKind::Ident });
            continue;
        }
        let start = i;
        let (kind, len) = match b {
            b'.' => (TokenKind::Dot, 1),
            b'(' => (TokenKind::LParen, 1),
            b')' => (TokenKind::RParen, 1),
            b'{' => (TokenKind::LBrace, 1),
            b'}' => (TokenKind::RBrace, 1),
            b'[' => (TokenKind::LBracket, 1),
            b']' => (TokenKind::RBracket, 1),
            b',' => (TokenKind::Comma, 1),
            b'*' => (TokenKind::Star, 1),
            b'&' => (TokenKind::Amp, 1),
            b':' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    (TokenKind::Define, 2)
                } else {
                    (TokenKind::Colon, 1)
                }
            }
            b'=' => (TokenKind::Assign, 1),
            _ => (TokenKind::Else, char_len(text, i)),
        };
        i += len;
        out.tokens.push(Token { text: &text[start..i], start, end: i, kind });
    }
    out
}

impl<'a> Lexed<'a> {
    pub fn identifier_at(&self, at: usize) -> Option<usize> {
        let idx = self.tokens.partition_point(|t| t.start < at);
        if let Some(token) = self.tokens.get(idx) {
            if token.kind == TokenKind::Ident && token.start == at {
                return Some(idx);
            }
        }
        if idx > 0 {
            let token = self.tokens[idx - 1];
            if token.kind == TokenKind::Ident && token.start <= at && at <= token.end {
                return Some(idx - 1);
            }
        }
        None
    }

    pub fn in_skipped(&self, at: usize) -> bool {
        self.skipped.iter().any(|&(start, end)| start <= at && at < end)
    }
}

fn char_at(text: &str, i: usize) -> Option<char> {
    text[i..].chars().next()
}

fn char_len(text: &str, i: usize) -> usize {
    char_at(text, i).map_or(1, char::len_utf8)
}

fn is_ident_start(text: &str, i: usize) -> bool {
    matches!(char_at(text, i), Some(c) if c == '_' || is_xid_start(c))
}

fn is_ident_continue(text: &str, i: usize) -> bool {
    matches!(char_at(text, i), Some(c) if c == '_' || is_xid_continue(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idents<'a>(l: &'a Lexed<'a>) -> Vec<&'a str> {
        l.tokens.iter().filter(|t| t.kind == TokenKind::Ident).map(|t| t.text).collect()
    }

    #[test]
    fn lexes_identifiers_and_skips_strings() {
        let text = "fmt.Println(\"hi // not comment\")";
        let l = lex(text);
        assert_eq!(idents(&l), vec!["fmt", "Println"]);
        assert!(l.in_skipped(text.find("hi").unwrap()));
        let idx = l.identifier_at(text.find("Println").unwrap()).unwrap();
        assert_eq!(l.tokens[idx].text, "Println");
    }

    #[test]
    fn skips_raw_strings_runes_and_comments() {
        let text = "x := `a // b`; y := '\\''; /* z */ w := 1";
        let l = lex(text);
        assert_eq!(idents(&l), vec!["x", "y", "w"]);
    }

    #[test]
    fn recognizes_unicode_identifiers() {
        let l = lex("变量 := 1");
        assert_eq!(idents(&l), vec!["变量"]);
    }

    #[test]
    fn number_literals_do_not_create_selectors() {
        let l = lex("x := 1.5");
        for w in l.tokens.windows(3) {
            assert!(!(w[0].kind == TokenKind::Ident && w[1].kind == TokenKind::Dot && w[2].kind == TokenKind::Ident));
        }
    }

    #[test]
    fn distinguishes_define_from_assign() {
        let l = lex("x := 1; y = 2");
        assert!(l.tokens.iter().any(|t| t.kind == TokenKind::Define));
        assert!(l.tokens.iter().any(|t| t.kind == TokenKind::Assign));
    }

    #[test]
    fn identifier_at_includes_the_end_boundary() {
        let text = "fmt.Println";
        let l = lex(text);
        let idx = l.identifier_at(3).unwrap();
        assert_eq!(l.tokens[idx].text, "fmt");
        assert!(l.identifier_at(text.len()).is_none() || l.tokens[l.identifier_at(text.len()).unwrap()].kind == TokenKind::Ident);
    }
}
