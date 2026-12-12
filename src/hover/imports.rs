use crate::hover::lexer::{Lexed, Token, TokenKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub alias: String,
    pub path: String,
}

pub fn parse(lexed: &Lexed<'_>) -> Vec<Import> {
    let tokens = &lexed.tokens;
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].kind == TokenKind::Ident && tokens[i].text == "import" {
            i += 1;
            if i < tokens.len() && tokens[i].kind == TokenKind::LParen {
                i += 1;
                while i < tokens.len() && tokens[i].kind != TokenKind::RParen {
                    if let Some((import, next)) = parse_spec(tokens, i) {
                        out.push(import);
                        i = next;
                    } else {
                        i += 1;
                    }
                }
                i += 1;
                continue;
            }
            if let Some((import, next)) = parse_spec(tokens, i) {
                out.push(import);
                i = next;
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn package_path<'a>(imports: &'a [Import], alias: &str) -> Option<&'a str> {
    imports.iter().find(|import| import.alias == alias).map(|import| import.path.as_str())
}

fn parse_spec(tokens: &[Token<'_>], i: usize) -> Option<(Import, usize)> {
    let mut j = i;
    let mut alias = None;
    match tokens.get(j)?.kind {
        TokenKind::Str => {}
        TokenKind::Ident => {
            alias = Some(tokens[j].text.to_string());
            j += 1;
        }
        TokenKind::Dot => {
            alias = Some(".".to_string());
            j += 1;
        }
        _ => return None,
    }
    let token = tokens.get(j)?;
    if token.kind != TokenKind::Str {
        return None;
    }
    let path = unquote(token.text)?;
    let alias = alias.unwrap_or_else(|| {
        path.rsplit('/').next().unwrap_or(path.as_str()).to_string()
    });
    Some((Import { alias, path }, j + 1))
}

fn unquote(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hover::lexer::lex;

    #[test]
    fn parses_single_import() {
        let imports = parse(&lex("import \"fmt\""));
        assert_eq!(imports, vec![Import { alias: "fmt".into(), path: "fmt".into() }]);
    }

    #[test]
    fn parses_aliased_import() {
        let imports = parse(&lex("import f \"fmt\""));
        assert_eq!(imports, vec![Import { alias: "f".into(), path: "fmt".into() }]);
    }

    #[test]
    fn parses_grouped_imports_with_dot_and_blank() {
        let imports = parse(&lex("import (\n\t\"fmt\"\n\th \"net/http\"\n\t. \"strings\"\n\t_ \"os\"\n)"));
        assert_eq!(imports.len(), 4);
        assert_eq!(imports[0], Import { alias: "fmt".into(), path: "fmt".into() });
        assert_eq!(imports[1], Import { alias: "h".into(), path: "net/http".into() });
        assert_eq!(imports[2], Import { alias: ".".into(), path: "strings".into() });
        assert_eq!(imports[3], Import { alias: "_".into(), path: "os".into() });
    }

    #[test]
    fn default_alias_is_the_last_path_segment() {
        let imports = parse(&lex("import (\n\t\"net/http\"\n\t\"go/types\"\n)"));
        assert_eq!(imports[0].alias, "http");
        assert_eq!(imports[1].alias, "types");
    }

    #[test]
    fn looks_up_package_paths_by_alias() {
        let imports = parse(&lex("import h \"net/http\""));
        assert_eq!(package_path(&imports, "h"), Some("net/http"));
        assert_eq!(package_path(&imports, "http"), None);
    }
}
