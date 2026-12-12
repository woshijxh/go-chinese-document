pub mod card;
pub mod imports;
pub mod lexer;
pub mod resolve;

use openidea_plugin::hover::{Document, Hover};
use openidea_plugin::{text, Position, Range};

const MAX_DOCUMENT: usize = 2 * 1024 * 1024;

pub fn hover(doc: &Document, at: Position) -> Option<Hover> {
    if doc.language != "go" {
        return None;
    }
    if !doc.path.is_empty() && !doc.path.ends_with(".go") {
        return None;
    }
    if doc.text.len() > MAX_DOCUMENT {
        return None;
    }

    let offset = text::offset(&doc.text, at)?;
    let lexed = lexer::lex(&doc.text);
    let import_list = imports::parse(&lexed);
    let index = lexed.identifier_at(offset)?;
    let entry = resolve::resolve(&lexed, &import_list, offset)?;
    let token = lexed.tokens[index];
    let range = Range {
        start: text::position(&doc.text, token.start),
        end: text::position(&doc.text, token.end),
    };
    Some(Hover::new(card::render(entry)).range(range))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(source: &str, path: &str, language: &str) -> Document {
        Document {
            path: path.to_string(),
            language: language.to_string(),
            version: 1,
            text: source.to_string(),
        }
    }

    fn position(source: &str, needle: &str) -> Position {
        let at = source.rfind(needle).expect(needle) + needle.len() / 2;
        text::position(source, at)
    }

    fn hover_at(source: &str, needle: &str) -> Option<Hover> {
        hover(&document(source, "/tmp/main.go", "go"), position(source, needle))
    }

    #[test]
    fn hovers_go_stdlib_symbols() {
        let source = "import \"fmt\"\nfunc main() { fmt.Println(\"hi\") }";
        let result = hover_at(source, "Println").expect("no hover");
        assert!(result.markdown.contains("写入标准输出"), "{}", result.markdown);
        assert!(result.markdown.contains("func Println"), "{}", result.markdown);
        let range = result.range.expect("missing range");
        assert_eq!(range.start.line, 1);
        assert!(range.end.character > range.start.character);
    }

    #[test]
    fn ignores_non_go_documents() {
        let source = "fmt.Println(\"hi\")";
        assert!(hover(&document(source, "/tmp/a.md", "markdown"), position(source, "Println")).is_none());
        assert!(hover(&document(source, "/tmp/go.mod", "go"), position(source, "Println")).is_none());
    }

    #[test]
    fn handles_untitled_documents() {
        let source = "import \"fmt\"\nfunc main() { fmt.Println(\"hi\") }";
        let result = hover(&document(source, "", "go"), position(source, "Println"));
        assert!(result.is_some());
    }

    #[test]
    fn ignores_large_documents() {
        let source = "x".repeat(MAX_DOCUMENT + 1);
        assert!(hover(&document(&source, "/tmp/main.go", "go"), Position::new(0, 0)).is_none());
    }

    #[test]
    fn ignores_strings_and_comments() {
        let source = "// fmt.Println\nvar s = \"fmt.Println\"";
        assert!(hover_at(source, "Println").is_none());
    }
}
