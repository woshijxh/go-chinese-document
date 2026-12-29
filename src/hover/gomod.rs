use openidea_plugin::hover::{Document, Hover};
use openidea_plugin::{text, Position, Range};

pub struct Directive {
    pub file: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub doc: &'static str,
    pub example: &'static str,
    pub url: &'static str,
}

const MOD_REF: &str = "https://go.dev/ref/mod";
const WORK_REF: &str = "https://go.dev/ref/mod#workspaces";

pub const DIRECTIVES: &[Directive] = &[
    Directive {
        file: "go.mod",
        name: "module",
        summary: "声明当前模块的模块路径",
        doc: "声明当前模块的模块路径（module path）。模块路径是 go 工具解析 import 路径的根，也是其他模块引用本模块时使用的前缀。",
        example: "module example.com/project",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "go",
        summary: "声明模块要求的 Go 语言版本",
        doc: "声明本模块要求的最低 Go 语言版本（例如 `go 1.24`）。go 命令据此启用对应的语言特性和标准库行为。",
        example: "go 1.24",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "toolchain",
        summary: "声明建议使用的 Go 工具链版本",
        doc: "声明本模块默认建议使用的 Go 工具链版本（例如 `toolchain go1.27.1`）。本地 Go 版本较旧时，go 命令可切换或下载该工具链。",
        example: "toolchain go1.27.1",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "godebug",
        summary: "设置默认启用的 GODEBUG 选项",
        doc: "为当前模块设置默认的 GODEBUG 选项（`key=value`），用于临时切换标准库的兼容行为。可重复多行声明。",
        example: "godebug panicnil=1",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "require",
        summary: "声明模块依赖及其最低版本",
        doc: "声明本模块依赖的模块以及所需的最低版本。例如 `require example.com/lib v1.2.3`。",
        example: "require example.com/lib v1.2.3",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "exclude",
        summary: "排除某个模块的特定版本",
        doc: "排除某个模块的特定版本，使其不参与模块版本选择。",
        example: "exclude example.com/lib v1.2.3",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "replace",
        summary: "替换模块或版本为另一个模块或本地目录",
        doc: "将某个模块（或其特定版本）替换为另一个模块版本或本地目录。本地目录替换常用于联调尚未发布的模块。",
        example: "replace example.com/old => ../local",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "retract",
        summary: "标记本模块已发布的应撤回版本",
        doc: "标记本模块已发布的某些版本为撤回（retract），`go get` 默认不会选择这些版本。",
        example: "retract [v1.0.0, v1.1.0]",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "tool",
        summary: "声明本模块的 Go 工具依赖",
        doc: "声明本模块使用的 Go 工具依赖（Go 1.24+），例如 `tool example.com/cmd/foo`。",
        example: "tool example.com/cmd/foo",
        url: MOD_REF,
    },
    Directive {
        file: "go.mod",
        name: "ignore",
        summary: "声明 go 命令忽略的目录",
        doc: "声明 go 命令在匹配包时应忽略的目录（Go 1.25+），例如 `ignore ./testdata`。",
        example: "ignore ./testdata",
        url: MOD_REF,
    },
    Directive {
        file: "go.work",
        name: "go",
        summary: "声明工作区使用的 Go 语言版本",
        doc: "声明当前工作区（workspace）的 Go 语言版本，例如 `go 1.24`。",
        example: "go 1.24",
        url: WORK_REF,
    },
    Directive {
        file: "go.work",
        name: "toolchain",
        summary: "声明工作区建议使用的 Go 工具链",
        doc: "声明工作区默认建议使用的 Go 工具链版本，例如 `toolchain go1.27.1`。",
        example: "toolchain go1.27.1",
        url: WORK_REF,
    },
    Directive {
        file: "go.work",
        name: "godebug",
        summary: "设置工作区默认的 GODEBUG 选项",
        doc: "为当前工作区设置默认的 GODEBUG 选项（`key=value`），可重复多行声明。",
        example: "godebug panicnil=1",
        url: WORK_REF,
    },
    Directive {
        file: "go.work",
        name: "use",
        summary: "将本地模块目录加入工作区",
        doc: "将包含 go.mod 的目录对应的模块加入当前工作区（workspace）。例如 `use ./app`，也可以使用 `use ( ... )` 块列出多个目录。",
        example: "use ./app",
        url: WORK_REF,
    },
    Directive {
        file: "go.work",
        name: "replace",
        summary: "覆盖工作区中各模块的 replace 声明",
        doc: "替换模块或版本；工作区中的 replace 优先于各模块 go.mod 中的 replace 声明。",
        example: "replace example.com/old => ../local",
        url: WORK_REF,
    },
];

pub fn find(file: &str, name: &str) -> Option<&'static Directive> {
    DIRECTIVES.iter().find(|directive| directive.file == file && directive.name == name)
}

pub fn markdown(directive: &Directive) -> String {
    format!(
        "### 中文文档 · {} 指令 · {}\n\n```\n{}\n```\n\n---\n\n{}\n\n[打开官网（Go 模块参考）]({})",
        directive.file, directive.name, directive.example, directive.doc, directive.url
    )
}

pub fn hover(doc: &Document, at: Position) -> Option<Hover> {
    let file = match doc.language.as_str() {
        "go.mod" => "go.mod",
        "go.work" => "go.work",
        _ => return None,
    };
    let offset = text::offset(&doc.text, at)?;
    let line_start = doc.text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let line_end = doc.text[offset..].find('\n').map_or(doc.text.len(), |index| offset + index);
    let line = &doc.text[line_start..line_end];
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let keyword = trimmed
        .split(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("");
    if keyword.is_empty() {
        return None;
    }
    let keyword_start = line_start + indent;
    let keyword_end = keyword_start + keyword.len();
    if offset < keyword_start || offset > keyword_end {
        return None;
    }
    let directive = find(file, keyword)?;
    let markdown = markdown(directive);
    let range = Range {
        start: text::position(&doc.text, keyword_start),
        end: text::position(&doc.text, keyword_end),
    };
    Some(Hover::new(markdown).range(range))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(language: &str, source: &str) -> Document {
        Document {
            path: format!("/tmp/{language}"),
            language: language.to_string(),
            version: 1,
            text: source.to_string(),
        }
    }

    fn hover_at(language: &str, source: &str, needle: &str) -> Option<Hover> {
        let at = source.find(needle).expect(needle) + needle.len() / 2;
        hover(&document(language, source), text::position(source, at))
    }

    #[test]
    fn hovers_go_mod_directives() {
        let source = "module example.com/project\n\ngo 1.24\n\nrequire (\n\texample.com/lib v1.2.3\n)\n";
        let module = hover_at("go.mod", source, "module").expect("module hover");
        assert!(module.markdown.contains("go.mod 指令 · module"), "{}", module.markdown);
        assert!(module.markdown.contains("模块路径"), "{}", module.markdown);
        let require = hover_at("go.mod", source, "require").expect("require hover");
        assert!(require.markdown.contains("依赖的模块"), "{}", require.markdown);
    }

    #[test]
    fn hovers_go_work_directives() {
        let source = "go 1.24\n\nuse (\n\t./app\n\t./lib\n)\n";
        let use_directive = hover_at("go.work", source, "use").expect("use hover");
        assert!(use_directive.markdown.contains("go.work 指令 · use"), "{}", use_directive.markdown);
        assert!(use_directive.markdown.contains("工作区"), "{}", use_directive.markdown);
    }

    #[test]
    fn ignores_non_directives_and_other_languages() {
        assert!(hover_at("go.mod", "// module comment\nmodule example.com/x\n", "comment").is_none());
        assert!(hover_at("go.mod", "module example.com/x\n", "example.com").is_none());
        assert!(hover_at("go.mod", "use ./app\n", "use").is_none());
        assert!(hover_at("go", "module example.com/x\n", "module").is_none());
    }
}
