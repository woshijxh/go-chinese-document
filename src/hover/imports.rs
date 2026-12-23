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

/// The import path whose string literal contains `at`, with its byte span.
pub fn path_at(lexed: &Lexed<'_>, at: usize) -> Option<(String, usize, usize)> {
    let tokens = &lexed.tokens;
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].kind == TokenKind::Ident && tokens[i].text == "import" {
            i += 1;
            if i < tokens.len() && tokens[i].kind == TokenKind::LParen {
                i += 1;
                while i < tokens.len() && tokens[i].kind != TokenKind::RParen {
                    if let Some(found) = path_token_at(tokens, i, at) {
                        return Some(found);
                    }
                    i += 1;
                }
                i += 1;
                continue;
            }
            if let Some(found) = path_token_at(tokens, i, at) {
                return Some(found);
            }
        }
        i += 1;
    }
    None
}

fn path_token_at(tokens: &[Token<'_>], i: usize, at: usize) -> Option<(String, usize, usize)> {
    let token = tokens.get(i)?;
    if token.kind != TokenKind::Str || at < token.start || at > token.end {
        return None;
    }
    Some((unquote(token.text)?, token.start, token.end))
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
        crate::data::package_name(&path)
            .map(str::to_string)
            .unwrap_or_else(|| default_alias(&path))
    });
    Some((Import { alias, path }, j + 1))
}

fn default_alias(path: &str) -> String {
    let mut segments = path.rsplit('/');
    let last = segments.next().unwrap_or(path);
    if is_version_segment(last) {
        if let Some(previous) = segments.next() {
            return previous.to_string();
        }
    }
    last.to_string()
}

fn is_version_segment(segment: &str) -> bool {
    let Some(rest) = segment.strip_prefix('v') else {
        return false;
    };
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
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
    fn default_alias_skips_a_version_segment() {
        let imports = parse(&lex("import \"math/rand/v2\""));
        assert_eq!(imports[0].alias, "rand");
        assert_eq!(imports[0].path, "math/rand/v2");
    }

    #[test]
    fn default_alias_uses_the_declared_package_name() {
        let imports = parse(&lex(
            "import (\n\t\"github.com/redis/go-redis/v9\"\n\t\"github.com/go-playground/validator/v10\"\n\t\"go.laravel.com\"\n)",
        ));
        assert_eq!(
            imports[0],
            Import {
                alias: "redis".into(),
                path: "github.com/redis/go-redis/v9".into()
            }
        );
        assert_eq!(
            imports[1],
            Import {
                alias: "validator".into(),
                path: "github.com/go-playground/validator/v10".into()
            }
        );
        assert_eq!(
            imports[2],
            Import {
                alias: "laravel".into(),
                path: "go.laravel.com".into()
            }
        );
    }

    #[test]
    fn explicit_alias_wins_over_the_declared_package_name() {
        let imports = parse(&lex("import r \"github.com/redis/go-redis/v9\""));
        assert_eq!(
            imports[0],
            Import {
                alias: "r".into(),
                path: "github.com/redis/go-redis/v9".into()
            }
        );
    }

    #[test]
    fn finds_import_paths_by_offset() {
        let source = "import (\n\t\"fmt\"\n\th \"net/http\"\n)";
        let lexed = lex(source);
        let at = source.rfind("\"net/http\"").expect("path") + 1;
        let (path, start, end) = path_at(&lexed, at).expect("no import path");
        assert_eq!(path, "net/http");
        assert!(start < at && at < end);
        let at = source.find("\"fmt\"").expect("fmt") + 1;
        assert_eq!(path_at(&lexed, at).map(|found| found.0).as_deref(), Some("fmt"));
    }

    #[test]
    fn looks_up_package_paths_by_alias() {
        let imports = parse(&lex("import h \"net/http\""));
        assert_eq!(package_path(&imports, "h"), Some("net/http"));
        assert_eq!(package_path(&imports, "http"), None);
    }
}
