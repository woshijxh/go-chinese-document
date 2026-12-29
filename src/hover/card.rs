use crate::data::{Entry, Kind, GO_VERSION, SOURCE_COMMIT};

const MAX_CARD: usize = 16 * 1024;
const MAX_PAGE: usize = 1 << 20;
const MAX_SIG: usize = 4 * 1024;

pub fn render(entry: &Entry) -> String {
    render_with_limit(entry, MAX_CARD)
}

pub fn render_page(entry: &Entry) -> String {
    render_with_limit(entry, MAX_PAGE)
}

fn render_with_limit(entry: &Entry, max: usize) -> String {
    let version = GO_VERSION.strip_prefix("go").unwrap_or(GO_VERSION);
    let header = if entry.pkg == "builtin" {
        let name = if entry.recv.is_empty() {
            entry.name.to_string()
        } else {
            format!("{}.{}", entry.recv, entry.name)
        };
        format!("### 中文文档 · Go {version} · 内置 · {name}")
    } else if entry.pkg.contains('.') {
        format!("### 中文文档 · 第三方包 · {} · {}", entry.pkg, kind_label(entry.kind))
    } else {
        format!("### 中文文档 · Go {version} 标准库 · {} · {}", entry.pkg, kind_label(entry.kind))
    };

    let sig = truncate_utf8(entry.sig.trim(), MAX_SIG);
    let code = if sig.is_empty() {
        String::new()
    } else {
        format!("```go\n{sig}\n```\n\n")
    };
    let prefix = format!("{header}\n\n{code}---\n\n");
    let translation = format!(
        "https://github.com/SMILEWYH/go-docs-zh/blob/{SOURCE_COMMIT}/_content/pkg/{}/index.html",
        entry.pkg
    );
    let footer = if entry.pkg.contains('.') {
        let license = if entry.license.is_empty() {
            "开源许可见 NOTICE".to_string()
        } else {
            format!("框架源码 {}", entry.license)
        };
        format!("[打开官网（pkg.go.dev）]({}) · 机器翻译（{license}）", entry.url)
    } else {
        format!(
            "[打开官网（pkg.go.dev）]({}) · 开源来源：[SMILEWYH/go-docs-zh](https://github.com/SMILEWYH/go-docs-zh)（BSD-3） · [本页译文]({translation})",
            entry.url
        )
    };
    let suffix = format!("\n\n---\n\n{footer}");

    let doc = entry.doc.trim();
    let mut examples = String::new();
    for example in entry.examples {
        let example = example.trim();
        if example.is_empty() {
            continue;
        }
        if !examples.is_empty() {
            examples.push_str("\n\n");
        }
        examples.push_str(example);
    }
    let budget = max.saturating_sub(prefix.len() + suffix.len() + 8);
    let body = if examples.is_empty() {
        truncate_fragment(doc, budget)
    } else {
        let examples = truncate_fragment(&examples, budget);
        let sep = if doc.is_empty() || examples.is_empty() { "" } else { "\n\n" };
        let doc_budget = budget.saturating_sub(examples.len() + sep.len());
        let doc = truncate_fragment(doc, doc_budget);
        if doc.is_empty() {
            examples
        } else if examples.is_empty() {
            doc
        } else {
            format!("{doc}{sep}{examples}")
        }
    };

    if body.is_empty() {
        format!("{prefix}{footer}")
    } else {
        format!("{prefix}{body}{suffix}")
    }
}

fn truncate_fragment(text: &str, max: usize) -> String {
    let text = text.trim();
    if max == 0 {
        return String::new();
    }
    if text.len() <= max {
        if let Some(fence) = open_fence(text) {
            let needed = fence.len() + 2;
            if text.len() + needed <= max {
                return format!("{text}\n{fence}\n");
            }
        } else {
            return text.to_string();
        }
    }
    let ellipsis = '…'.len_utf8();
    if max < ellipsis {
        return String::new();
    }
    let mut cut = max.saturating_sub(ellipsis).min(text.len());
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    loop {
        let mut out = format!("{}…", &text[..cut]);
        if let Some(fence) = open_fence(&out) {
            let needed = fence.len() + 2;
            if out.len() + needed <= max {
                out.push('\n');
                out.push_str(&fence);
                out.push('\n');
                return out;
            }
            if cut == 0 {
                return String::new();
            }
            cut = cut.saturating_sub(needed);
            while cut > 0 && !text.is_char_boundary(cut) {
                cut -= 1;
            }
            continue;
        }
        return out;
    }
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Func => "函数",
        Kind::Method => "方法",
        Kind::Type => "类型",
        Kind::Const => "常量",
        Kind::Var => "变量",
        Kind::Builtin => "内置",
        Kind::Package => "包",
        Kind::Field => "字段",
    }
}

/// The fence that is still open at the end of `doc`, if any, so a truncated
/// document cannot swallow the footer into a code block.
fn open_fence(doc: &str) -> Option<String> {
    let mut open: Option<(char, usize)> = None;
    for line in doc.lines() {
        let trimmed = line.trim_start();
        let Some(first) = trimmed.chars().next() else {
            continue;
        };
        if first != '`' && first != '~' {
            continue;
        }
        let count = trimmed.chars().take_while(|&c| c == first).count();
        if count < 3 {
            continue;
        }
        match open {
            None => open = Some((first, count)),
            Some((open_char, open_count)) => {
                if open_char == first && count >= open_count {
                    open = None;
                }
            }
        }
    }
    open.map(|(ch, count)| std::iter::repeat(ch).take(count).collect())
}

fn truncate_utf8(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut cut = max;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    text[..cut].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{builtin, find, Entry, Kind};

    #[test]
    fn renders_package_entry() {
        let entry = find("fmt", "", "Println").expect("missing fmt.Println");
        let md = render(entry);
        for want in [
            "### 中文文档 · Go 1.27.1 标准库 · fmt · 函数",
            "```go",
            "func Println",
            "写入标准输出",
            "https://pkg.go.dev/fmt#Println",
            "开源来源",
            "SMILEWYH/go-docs-zh",
        ] {
            assert!(md.contains(want), "missing {want:?} in:\n{md}");
        }
    }

    #[test]
    fn renders_builtin_header() {
        let entry = builtin("append").expect("missing append");
        let md = render(entry);
        assert!(md.contains("### 中文文档 · Go 1.27.1 · 内置 · append"), "card:\n{md}");
    }

    #[test]
    fn renders_package_without_a_signature() {
        let entry = crate::data::package("fmt").expect("missing fmt package");
        let md = render(entry);
        assert!(md.contains("### 中文文档 · Go 1.27.1 标准库 · fmt · 包"), "card:\n{md}");
        assert!(md.contains("fmt 包"), "card:\n{md}");
        assert!(md.contains("#### 示例 (Formats)"), "card:\n{md}");
        assert!(
            !md.contains("```go\nfunc Println"),
            "package card must not start with a signature code block:\n{md}"
        );
    }

    #[test]
    fn renders_a_struct_field() {
        let entry = find("net/http", "Response", "StatusCode").expect("missing Response.StatusCode");
        let md = render(entry);
        assert!(md.contains("### 中文文档 · Go 1.27.1 标准库 · net/http · 字段"), "card:\n{md}");
        assert!(md.contains("StatusCode int"), "card:\n{md}");
        assert!(md.contains("例如 200"), "card:\n{md}");
    }

    #[test]
    fn renders_a_framework_card() {
        let entry = find("github.com/gin-gonic/gin", "", "Default").expect("missing gin.Default");
        let md = render(entry);
        assert!(md.contains("### 中文文档 · 第三方包 · github.com/gin-gonic/gin · 函数"), "card:\n{md}");
        assert!(md.contains("机器翻译（框架源码 MIT）"), "card:\n{md}");
    }

    fn third_party_entry(license: &'static str) -> Entry {
        Entry {
            key: "example.com/fw||New",
            kind: Kind::Func,
            sig: "func New()",
            doc: "创建应用。",
            examples: &[],
            pkg: "example.com/fw",
            recv: "",
            name: "New",
            results: &[],
            var_type: None,
            container: crate::data::Container::None,
            container_depth: 0,
            url: "https://pkg.go.dev/example.com/fw#New",
            license,
        }
    }

    #[test]
    fn renders_the_library_license_in_the_footer() {
        let md = render(&third_party_entry("Apache-2.0"));
        assert!(md.contains("机器翻译（框架源码 Apache-2.0）"), "card:\n{md}");
        let md = render(&third_party_entry("BSD-2-Clause"));
        assert!(md.contains("机器翻译（框架源码 BSD-2-Clause）"), "card:\n{md}");
    }

    #[test]
    fn renders_real_library_licenses_in_the_footer() {
        for (pkg, name, license) in [
            ("github.com/redis/go-redis/v9", "NewClient", "BSD-2-Clause"),
            ("github.com/beego/beego/v2/server/web", "NewControllerRegister", "Apache-2.0"),
            ("github.com/gin-gonic/gin", "Default", "MIT"),
        ] {
            let entry = find(pkg, "", name).unwrap_or_else(|| panic!("missing {pkg}.{name}"));
            let md = render(entry);
            assert!(md.contains(&format!("机器翻译（框架源码 {license}）")), "card:\n{md}");
        }
    }

    #[test]
    fn renders_inherited_library_license_on_promoted_entries() {
        let entry = find("github.com/jmoiron/sqlx", "Conn", "BeginTx")
            .expect("missing sqlx.Conn.BeginTx");
        let md = render(entry);
        assert!(md.contains("机器翻译（框架源码 MIT）"), "card:\n{md}");
    }

    #[test]
    fn falls_back_to_notice_when_license_is_missing() {
        let md = render(&third_party_entry(""));
        assert!(md.contains("机器翻译（开源许可见 NOTICE）"), "card:\n{md}");
    }

    #[test]
    fn closes_a_truncated_code_fence_before_the_footer() {
        let entry = Entry {
            key: "x||Y",
            kind: Kind::Type,
            sig: "type Y string",
            doc: "正文\n\n```go\nfunc x()",
            examples: &[],
            pkg: "x",
            recv: "",
            name: "Y",
            results: &[],
            var_type: None,
            container: crate::data::Container::None,
            container_depth: 0,
            url: "https://pkg.go.dev/x#Y",
            license: "",
        };
        let md = render(&entry);
        assert_eq!(md.matches("```").count() % 2, 0, "card:\n{md}");
    }

    #[test]
    fn package_cards_close_truncated_fences() {
        for pkg in ["runtime/metrics", "text/template"] {
            let entry = crate::data::package(pkg).expect(pkg);
            let md = render(entry);
            assert_eq!(md.matches("```").count() % 2, 0, "{pkg} card:\n{md}");
        }
    }

    #[test]
    fn truncates_long_documents_but_keeps_the_link() {
        let doc: &'static str = Box::leak("中".repeat(20000).into_boxed_str());
        let entry = Entry {
            key: "x||Y",
            kind: Kind::Type,
            sig: "type Y struct{}",
            doc,
            examples: &[],
            pkg: "x",
            recv: "",
            name: "Y",
            results: &[],
            var_type: None,
            container: crate::data::Container::None,
            container_depth: 0,
            url: "https://pkg.go.dev/x#Y",
            license: "",
        };
        let md = render(&entry);
        assert!(md.len() <= 16 * 1024, "card is {} bytes", md.len());
        assert!(md.contains("打开官网（pkg.go.dev）"), "card lost its footer:\n{md}");
    }

    #[test]
    fn renders_full_page_with_official_link() {
        let doc: &'static str = Box::leak("中".repeat(20000).into_boxed_str());
        let entry = Entry {
            key: "x||Y",
            kind: Kind::Type,
            sig: "type Y struct{}",
            doc,
            examples: &[],
            pkg: "x",
            recv: "",
            name: "Y",
            results: &[],
            var_type: None,
            container: crate::data::Container::None,
            container_depth: 0,
            url: "https://pkg.go.dev/x#Y",
            license: "",
        };
        let md = render_page(&entry);
        assert!(md.len() <= 1 << 20, "page is {} bytes", md.len());
        assert!(md.contains(doc), "page truncated the local translation");
        assert!(
            md.contains("[打开官网（pkg.go.dev）](https://pkg.go.dev/x#Y)"),
            "page lost the official link:\n{}",
            &md[..md.len().min(300)]
        );
    }

    #[test]
    fn keeps_examples_when_truncating_long_documents() {
        let doc: &'static str = Box::leak("中".repeat(20000).into_boxed_str());
        let entry = Entry {
            key: "x||Y",
            kind: Kind::Type,
            sig: "type Y struct{}",
            doc,
            examples: &["#### 示例 (Y)\n\n```go\nvar y Y\n```"],
            pkg: "x",
            recv: "",
            name: "Y",
            results: &[],
            var_type: None,
            container: crate::data::Container::None,
            container_depth: 0,
            url: "https://pkg.go.dev/x#Y",
            license: "",
        };
        let md = render(&entry);
        assert!(md.len() <= 16 * 1024, "card is {} bytes", md.len());
        assert!(md.contains("#### 示例 (Y)"), "examples were truncated away:\n{md}");
        assert!(md.contains("打开官网（pkg.go.dev）"), "card lost its footer:\n{md}");
        assert_eq!(md.matches("```").count() % 2, 0, "card:\n{md}");
    }
}
