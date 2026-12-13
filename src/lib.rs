mod data;
mod hover;

use openidea_plugin::hover::{Document, Hover, HoverProvider};
use openidea_plugin::{register_plugin, Error, Invocation, Plugin, Position};

#[derive(Default)]
pub struct GoChineseDocument;

impl Plugin for GoChineseDocument {
    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(format!("unknown command {id}").into())
    }
}

impl HoverProvider for GoChineseDocument {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        let hide_empty_docs = openidea_plugin::host::setting_bool("hideEmptyDocs").unwrap_or(false);
        hover::hover_with(doc, at, hide_empty_docs)
    }
}

register_plugin!(GoChineseDocument, hover);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::text;
    use openidea_plugin::mock::MockHost;

    fn document(source: &str) -> Document {
        Document {
            path: "/tmp/main.go".into(),
            language: "go".into(),
            version: 1,
            text: source.into(),
        }
    }

    fn position(source: &str, needle: &str) -> Position {
        let at = source.rfind(needle).expect(needle) + needle.len() / 2;
        text::position(source, at)
    }

    #[test]
    fn hide_empty_docs_setting_is_honored() {
        let mock = MockHost::install();
        let source = "import \"crypto/tls\"\nfunc f(cs tls.CipherSuite) { _ = cs.Name }";
        let at = position(source, "Name");
        let mut plugin = GoChineseDocument;

        mock.set_setting("hideEmptyDocs", "false");
        assert!(plugin.hover(&document(source), at).is_some());

        mock.set_setting("hideEmptyDocs", "true");
        assert!(plugin.hover(&document(source), at).is_none());
    }
}
