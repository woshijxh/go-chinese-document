pub mod card;
pub mod imports;
pub mod lexer;
pub mod resolve;

use openidea_plugin::host;
use openidea_plugin::hover::{Document, Hover};
use openidea_plugin::{text, Position, Range};

const MAX_DOCUMENT: usize = 2 * 1024 * 1024;

const GO_KEYWORDS: &[&str] = &[
    "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough",
    "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range",
    "return", "select", "struct", "switch", "type", "var",
];

#[cfg(test)]
pub fn hover(doc: &Document, at: Position) -> Option<Hover> {
    hover_with(doc, at, false, false)
}

pub fn hover_with(
    doc: &Document,
    at: Position,
    hide_empty_docs: bool,
    hide_lsp: bool,
) -> Option<Hover> {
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
    let token = lexed.tokens[index];
    let range = Range {
        start: text::position(&doc.text, token.start),
        end: text::position(&doc.text, token.end),
    };

    if hide_lsp {
        if lexed.in_skipped(offset) || is_go_keyword(token.text) {
            return None;
        }
        if let Some(entry) = resolve::resolve(&lexed, &import_list, offset)
            && !entry.doc.trim().is_empty()
        {
            return Some(Hover::new(card::render(entry)).range(range));
        }
        return lsp_fallback(doc, at, range);
    }

    let entry = resolve::resolve(&lexed, &import_list, offset)?;
    if hide_empty_docs && entry.doc.trim().is_empty() {
        return None;
    }
    Some(Hover::new(card::render(entry)).range(range))
}

fn is_go_keyword(text: &str) -> bool {
    GO_KEYWORDS.contains(&text)
}

/// With gopls' hover hidden, read its English/project-source Markdown directly.
fn lsp_fallback(doc: &Document, at: Position, range: Range) -> Option<Hover> {
    let project = host::project_of(&doc.path)?;
    let markdown = project.lsp_hover_info(&doc.path, at).ok()??;
    if markdown.trim().is_empty() {
        return None;
    }
    Some(Hover::new(markdown).range(range))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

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

    fn hover_at_with(
        source: &str,
        needle: &str,
        hide_empty_docs: bool,
        hide_lsp: bool,
    ) -> Option<Hover> {
        hover_with(
            &document(source, "/tmp/main.go", "go"),
            position(source, needle),
            hide_empty_docs,
            hide_lsp,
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
    fn hovers_indexed_container_fields() {
        let source = "import \"net/http\"\nfunc f(rows []http.Cookie) { _ = rows[0].Name }";
        let card = hover_at(source, "Name").expect("no indexed field hover");
        assert!(card.markdown.contains("· 字段"), "{}", card.markdown);
        assert!(card.markdown.contains("Name string"), "{}", card.markdown);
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
        assert!(hover_at_with(source, "Name", false, false).is_some());
        assert!(hover_at_with(source, "Name", true, false).is_none());
    }

    #[test]
    fn hide_lsp_keeps_non_empty_chinese_cards() {
        let source = "import \"fmt\"\nfunc f() { fmt.Println(\"x\") }";
        let card = hover_at_with(source, "Println", false, true).expect("no Chinese card");
        assert!(card.markdown.contains("写入标准输出"), "{}", card.markdown);
        assert!(card.markdown.contains("### 中文文档"), "{}", card.markdown);
    }

    #[test]
    fn hide_lsp_falls_back_to_gopls_for_empty_chinese_cards() {
        let mock = MockHost::install();
        let source = "import \"crypto/tls\"\nfunc f(cs tls.CipherSuite) { _ = cs.Name }";
        let at = position(source, "Name");
        mock.set_lsp_hover("/project", "/project/main.go", at, "**Name** 官方英文原文");
        let card = hover_with(
            &document(source, "/project/main.go", "go"),
            at,
            false,
            true,
        )
        .expect("no fallback card");
        assert_eq!(card.markdown, "**Name** 官方英文原文");
        assert!(card.range.is_some());
    }

    #[test]
    fn hide_lsp_falls_back_for_project_symbols() {
        let mock = MockHost::install();
        let source = "package main\nfunc local() {}\nfunc f() { local() }\n";
        let at = position(source, "local");
        mock.set_lsp_hover("/project", "/project/main.go", at, "**local** 项目源码注释");
        let card = hover_with(
            &document(source, "/project/main.go", "go"),
            at,
            false,
            true,
        )
        .expect("no source fallback");
        assert_eq!(card.markdown, "**local** 项目源码注释");
    }

    #[test]
    fn hide_lsp_does_not_query_gopls_for_keywords() {
        let source = "package main\nfunc f() { if true {} }\n";
        assert!(hover_with(
            &document(source, "/project/main.go", "go"),
            position(source, "if"),
            false,
            true,
        )
        .is_none());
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
