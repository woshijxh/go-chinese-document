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
        hover::hover(doc, at)
    }
}

register_plugin!(GoChineseDocument, hover);
