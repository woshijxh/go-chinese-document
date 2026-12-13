pub mod card;
pub mod imports;
pub mod lexer;
pub mod resolve;

use openidea_plugin::hover::{Document, Hover};
use openidea_plugin::{text, Position, Range};

const MAX_DOCUMENT: usize = 2 * 1024 * 1024;

#[cfg(test)]
pub fn hover(doc: &Document, at: Position) -> Option<Hover> {
    hover_with(doc, at, false)
}

pub fn hover_with(doc: &Document, at: Position, hide_empty_docs: bool) -> Option<Hover> {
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
    if let Some((path, start, end)) = imports::path_at(&lexed, offset) {
        let entry = crate::data::package(&path)?;
        if hide_empty_docs && entry.doc.trim().is_empty() {
            return None;
        }
        let range = Range {
            start: text::position(&doc.text, start),
            end: text::position(&doc.text, end),
        };
        return Some(Hover::new(card::render(entry)).range(range));
    }

    let index = lexed.identifier_at(offset)?;
    let entry = resolve::resolve(&lexed, &import_list, offset)?;
    if hide_empty_docs && entry.doc.trim().is_empty() {
        return None;
    }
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

    fn hover_at_with(source: &str, needle: &str, hide_empty_docs: bool) -> Option<Hover> {
        hover_with(
            &document(source, "/tmp/main.go", "go"),
            position(source, needle),
            hide_empty_docs,
        )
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
    fn hovers_package_overview_and_struct_fields() {
        let source = "import \"net/http\"\nfunc f(resp *http.Response) { _ = http.Client{}; _ = resp.StatusCode }";
        let package = hover_at(source, "http.").expect("no package hover");
        assert!(package.markdown.contains("· 包"), "{}", package.markdown);
        let field = hover_at(source, "StatusCode").expect("no field hover");
        assert!(field.markdown.contains("· 字段"), "{}", field.markdown);
        assert!(field.markdown.contains("StatusCode int"), "{}", field.markdown);
        assert!(field.markdown.contains("例如 200"), "{}", field.markdown);
    }

    #[test]
    fn hovers_import_path_strings() {
        let source = "import \"net/http\"\nfunc f() { _ = http.Get }";
        let card = hover_at(source, "\"net/http\"").expect("no import path hover");
        assert!(card.markdown.contains("· 包"), "{}", card.markdown);
    }

    #[test]
    fn hovers_chained_fields() {
        let source = "import (\"net/http\"; \"net/url\")\nfunc f(resp *http.Response, req *http.Request) { _ = resp.Body.Close; _ = req.URL.Path }";
        let close = hover_at(source, "Close").expect("no Body.Close");
        assert!(close.markdown.contains("Close"), "{}", close.markdown);
        let path = hover_at(source, "Path").expect("no URL.Path");
        assert!(path.markdown.contains("Path string"), "{}", path.markdown);
    }

    #[test]
    fn hovers_composite_literal_field_names() {
        let source = "import \"net/http\"\nvar _ = http.Response{StatusCode: 200, Status: \"OK\"}";
        let status_code = hover_at(source, "StatusCode").expect("no key hover");
        assert!(status_code.markdown.contains("· 字段"), "{}", status_code.markdown);
        let status = hover_at(source, "Status:").expect("no later key hover");
        assert!(status.markdown.contains("· 字段"), "{}", status.markdown);
    }

    #[test]
    fn hovers_type_switch_cases() {
        let source = "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Client: v.Get(\"x\"); case *http.Server: v.ListenAndServe() } }";
        let get = hover_at(source, "Get").expect("no Client.Get");
        assert!(get.markdown.contains("· 方法"), "{}", get.markdown);
        let listen = hover_at(source, "ListenAndServe").expect("no Server.ListenAndServe");
        assert!(listen.markdown.contains("ListenAndServe"), "{}", listen.markdown);
    }

    #[test]
    fn hides_empty_docs_when_enabled() {
        let source = "import \"crypto/tls\"\nfunc f(cs tls.CipherSuite) { _ = cs.Name }";
        assert!(hover_at_with(source, "Name", false).is_some());
        assert!(hover_at_with(source, "Name", true).is_none());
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
