mod data;
mod hover;
mod search;
mod settings_sync;

use openidea_plugin::host::{self, Project};
use openidea_plugin::hover::{Document, Hover, HoverProvider};
use openidea_plugin::{
    register_plugin, Context, Error, Event, EventKind, Invocation, NotificationLevel, Plugin,
    Position,
};

const SETTING_HIDE_LSP: &str = "hideLspHover";
const SETTINGS_PATH: &str = ".openidea/settings.toml";

#[derive(Default)]
pub struct GoChineseDocument;

impl Plugin for GoChineseDocument {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        host::subscribe(EventKind::SettingsChanged)?;
        Ok(())
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        for event in events {
            if let Event::Other { kind, .. } = event
                && kind == "settings-changed"
            {
                sync_current(ctx);
            }
        }
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            search::COMMAND_OPEN => {
                let arg = arg.ok_or_else(|| Error::Invalid("缺少文档标识".into()))?;
                search::open_arg(arg)?;
                Ok(None)
            }
            search::COMMAND_SEARCH => search::run_search_command(ctx),
            _ => Err(format!("unknown command {id}").into()),
        }
    }
}

impl HoverProvider for GoChineseDocument {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        let hide_empty_docs = host::setting_bool("hideEmptyDocs").unwrap_or(false);
        let hide_lsp = host::setting_bool(SETTING_HIDE_LSP).unwrap_or(false);
        hover::hover_with(doc, at, hide_empty_docs, hide_lsp)
    }
}

/// The event fires once per affected project window, so sync only that project:
/// a project-level override must not overwrite other projects' settings.
fn sync_current(ctx: &Invocation) {
    let hide = host::setting_bool(SETTING_HIDE_LSP).unwrap_or(false);
    if let Some(project) = ctx.project() {
        sync_project(&project, hide);
    }
}

/// Only a missing file starts from empty; any other read error (permissions,
/// invalid UTF-8, I/O) must stop without creating or replacing the file.
fn settings_text(result: Result<String, Error>) -> Result<String, Error> {
    match result {
        Ok(text) => Ok(text),
        Err(Error::NotFound(_)) => Ok(String::new()),
        Err(error) => Err(error),
    }
}

fn sync_project(project: &Project, hide: bool) {
    let current = match settings_text(project.read_file(SETTINGS_PATH)) {
        Ok(text) => text,
        Err(error) => {
            host::notify(
                NotificationLevel::Warning,
                "Go 中文文档",
                &format!("读取项目设置失败，未修改项目设置：{error}"),
            );
            return;
        }
    };
    match settings_sync::apply_hide_lsp(&current, hide) {
        Ok((next, changed)) => {
            if changed {
                match project.write_file(SETTINGS_PATH, &next) {
                    Ok(()) => prompt_reload(project, hide),
                    Err(error) => host::notify(
                        NotificationLevel::Warning,
                        "Go 中文文档",
                        &format!("写入项目设置失败：{error}"),
                    ),
                }
            }
        }
        Err(message) => host::notify(NotificationLevel::Warning, "Go 中文文档", &message),
    }
}

fn reload_prompt(hide: bool) -> String {
    let action = if hide {
        "已隐藏 gopls 的悬浮，只显示中文文档与英文/源码回退"
    } else {
        "已恢复 gopls 的原生悬浮"
    };
    format!("{action}。重新打开项目或重启 OpenIDEA 后生效。")
}

fn prompt_reload(project: &Project, hide: bool) {
    let body = format!("{}是否立即重新打开项目？", reload_prompt(hide));
    match host::confirm("需要重新打开项目", &body) {
        Ok(true) => {
            let reopened = project
                .root()
                .ok()
                .map(|root| host::open_project(&root, false).is_ok())
                .unwrap_or(false);
            if !reopened {
                host::notify(
                    NotificationLevel::Warning,
                    "Go 中文文档",
                    "未能自动重新打开项目，请手动重开项目或重启 OpenIDEA 使设置生效。",
                );
            }
        }
        Ok(false) => host::notify(
            NotificationLevel::Info,
            "Go 中文文档",
            &format!("{}可在稍后自行重开项目生效。", reload_prompt(hide)),
        ),
        Err(_) => host::notify(NotificationLevel::Info, "Go 中文文档", &reload_prompt(hide)),
    }
}

register_plugin!(GoChineseDocument, hover, search);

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
    fn settings_text_only_creates_when_the_file_is_missing() {
        assert_eq!(settings_text(Ok("x".into())).unwrap(), "x");
        assert_eq!(settings_text(Err(Error::NotFound("x".into()))).unwrap(), "");
        assert!(settings_text(Err(Error::Invalid("bad utf-8".into()))).is_err());
        assert!(settings_text(Err(Error::Denied("project.read".into()))).is_err());
    }

    #[test]
    fn missing_settings_file_is_created() {
        let _mock = MockHost::install();
        let project = host::project_of("/project/main.go").expect("project");
        sync_project(&project, true);
        let written = project.read_file(SETTINGS_PATH).expect("settings file");
        assert!(written.contains("[languageServers.gopls]"), "{written}");
        assert!(!written.contains("\"hover\""), "{written}");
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
