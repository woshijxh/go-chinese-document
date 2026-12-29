use crate::data::{self, Entry, Kind, ENTRIES};
use crate::hover::card;
use crate::hover::gomod::{self, Directive};
use openidea_plugin::host;
use openidea_plugin::search::{SearchItem, SearchPage, SearchProvider, SearchTarget};
use openidea_plugin::{ContentTab, Error, Invocation, NotificationLevel, PickItem};

pub const CATEGORY_ID: &str = "go-docs";
pub const COMMAND_OPEN: &str = "open";
pub const COMMAND_SEARCH: &str = "search";

const MAX_QUERY_BYTES: usize = 1024;
const MAX_RESULTS: usize = 100;
const MAX_PICK_RESULTS: u32 = 20;
const MAX_TITLE_BYTES: usize = 1024;
const MAX_DESCRIPTION_BYTES: usize = 1024;
const MAX_TAB_KEY_UNITS: usize = 128;
const MAX_TAB_TITLE_UNITS: usize = 256;
#[cfg(test)]
const MAX_TAB_CONTENT_UNITS: usize = 1 << 20;

enum HitRef {
    Entry(&'static Entry),
    Directive(&'static Directive),
}

struct Hit {
    score: i32,
    hit: HitRef,
}

fn hit_order(hit: &HitRef) -> &str {
    match hit {
        HitRef::Entry(entry) => entry.key,
        HitRef::Directive(directive) => directive.file,
    }
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| {
        h[i..i + n.len()]
            .iter()
            .zip(n)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    find_ci(haystack, needle).is_some()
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

fn kind_bonus(kind: Kind) -> i32 {
    match kind {
        Kind::Func | Kind::Method => 20,
        Kind::Type => 15,
        Kind::Builtin => 12,
        Kind::Var | Kind::Const => 10,
        Kind::Package => 8,
        Kind::Field => 5,
    }
}

fn entry_title(entry: &Entry) -> String {
    match entry.kind {
        Kind::Package => {
            if entry.name.is_empty() {
                entry.pkg.to_string()
            } else {
                format!("{}（包 {}）", entry.pkg, entry.name)
            }
        }
        Kind::Builtin => {
            if entry.recv.is_empty() {
                format!("builtin.{}", entry.name)
            } else {
                format!("builtin.{}.{}", entry.recv, entry.name)
            }
        }
        _ if entry.recv.is_empty() => format!("{}.{}", entry.pkg, entry.name),
        _ => format!("{}.{}.{}", entry.pkg, entry.recv, entry.name),
    }
}

fn truncate_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut cut = max.saturating_sub("…".len());
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &text[..cut])
}

fn clean_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars() {
        if ch.is_whitespace() || ch.is_control() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(ch);
    }
    out.trim().to_string()
}

fn snippet(text: &str, query: &str, terms: &[&str]) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let match_at = find_ci(text, query).or_else(|| {
        terms
            .iter()
            .filter_map(|term| find_ci(text, term))
            .min()
    });
    let start = match match_at {
        Some(position) if position > 80 => {
            let mut cut = position - 80;
            while cut > 0 && !text.is_char_boundary(cut) {
                cut -= 1;
            }
            cut
        }
        _ => 0,
    };
    let mut end = (start + 400).min(text.len());
    while end > start && !text.is_char_boundary(end) {
        end -= 1;
    }
    let excerpt = clean_text(&text[start..end]);
    let excerpt = truncate_bytes(&excerpt, 360);
    if start > 0 {
        format!("…{excerpt}")
    } else {
        excerpt
    }
}

fn entry_matches(entry: &Entry, terms: &[&str]) -> bool {
    let fields = [entry.name, entry.recv, entry.pkg, entry.sig, entry.doc];
    terms
        .iter()
        .all(|term| fields.iter().any(|field| contains_ci(field, term)))
}

fn entry_score(entry: &Entry, query: &str, terms: &[&str]) -> i32 {
    let mut score = kind_bonus(entry.kind);
    if entry.name.eq_ignore_ascii_case(query) {
        score += 1000;
    } else if find_ci(entry.name, query) == Some(0) {
        score += 700;
    } else if contains_ci(entry.name, query) {
        score += 500;
    }
    if entry.pkg.eq_ignore_ascii_case(query) {
        score += 800;
    } else if contains_ci(entry.pkg, query) {
        score += 150;
    }
    if contains_ci(entry.sig, query) {
        score += 200;
    }
    if contains_ci(entry.doc, query) {
        score += 100;
    }
    for term in terms {
        if contains_ci(entry.name, term) {
            score += 120;
        } else if contains_ci(entry.pkg, term) {
            score += 50;
        } else if contains_ci(entry.doc, term) {
            score += 40;
        } else if contains_ci(entry.sig, term) {
            score += 20;
        }
    }
    score
}

fn directive_matches(directive: &Directive, terms: &[&str]) -> bool {
    let fields = [directive.file, directive.name, directive.summary, directive.doc, directive.example];
    terms
        .iter()
        .all(|term| fields.iter().any(|field| contains_ci(field, term)))
}

fn directive_score(directive: &Directive, query: &str) -> i32 {
    let mut score = 25;
    if directive.name.eq_ignore_ascii_case(query) {
        score += 1000;
    } else if find_ci(directive.name, query) == Some(0) {
        score += 700;
    } else if contains_ci(directive.name, query) {
        score += 500;
    }
    if contains_ci(directive.summary, query) {
        score += 200;
    }
    if contains_ci(directive.doc, query) {
        score += 100;
    }
    score
}

fn search_refs(query: &str) -> Result<Vec<Hit>, Error> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAX_QUERY_BYTES {
        return Ok(Vec::new());
    }
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut hits = Vec::new();
    for entry in ENTRIES {
        if entry_matches(entry, &terms) {
            hits.push(Hit {
                score: entry_score(entry, query, &terms),
                hit: HitRef::Entry(entry),
            });
        }
    }
    for directive in gomod::DIRECTIVES {
        if directive_matches(directive, &terms) {
            hits.push(Hit {
                score: directive_score(directive, query),
                hit: HitRef::Directive(directive),
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| hit_order(&a.hit).cmp(hit_order(&b.hit)))
    });
    Ok(hits)
}

fn search_items(query: &str, limit: u32) -> Result<(Vec<SearchItem>, bool), Error> {
    let trimmed = query.trim();
    if trimmed.len() > MAX_QUERY_BYTES {
        return Err(Error::Invalid("搜索关键词过长".into()));
    }
    let hits = search_refs(trimmed)?;
    let limit = limit.min(MAX_RESULTS as u32) as usize;
    let has_more = hits.len() > limit;
    let terms: Vec<&str> = trimmed.split_whitespace().collect();
    let items = hits
        .into_iter()
        .take(limit)
        .map(|hit| match hit.hit {
            HitRef::Entry(entry) => {
                let body = snippet(entry.doc, trimmed, &terms);
                let description = if body.is_empty() {
                    format!("{} · {}", kind_label(entry.kind), entry.sig)
                } else {
                    format!("{} · {}", kind_label(entry.kind), body)
                };
                SearchItem {
                    id: entry.key.to_string(),
                    title: truncate_bytes(&entry_title(entry), MAX_TITLE_BYTES),
                    description: Some(truncate_bytes(&description, MAX_DESCRIPTION_BYTES)),
                    target: SearchTarget::Command {
                        id: COMMAND_OPEN.to_string(),
                        arg: Some(entry.key.to_string()),
                    },
                }
            }
            HitRef::Directive(directive) => {
                let body = snippet(directive.doc, trimmed, &terms);
                let description = if body.is_empty() {
                    directive.summary.to_string()
                } else {
                    format!("{} · {}", directive.summary, body)
                };
                let id = directive_id(directive);
                SearchItem {
                    id: id.clone(),
                    title: truncate_bytes(
                        &format!("{} 指令：{}", directive.file, directive.name),
                        MAX_TITLE_BYTES,
                    ),
                    description: Some(truncate_bytes(&description, MAX_DESCRIPTION_BYTES)),
                    target: SearchTarget::Command {
                        id: COMMAND_OPEN.to_string(),
                        arg: Some(id),
                    },
                }
            }
        })
        .collect();
    Ok((items, has_more))
}

fn item_arg(item: &SearchItem) -> Option<&str> {
    match &item.target {
        SearchTarget::Command { id, arg } if id == COMMAND_OPEN => {
            arg.as_deref().or(Some(item.id.as_str()))
        }
        _ => None,
    }
}

fn directive_id(directive: &Directive) -> String {
    format!("directive:{}:{}", directive.file, directive.name)
}

fn truncate_utf16(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if text.encode_utf16().count() <= max {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let width = ch.len_utf16();
        if used + width > max - 1 {
            break;
        }
        out.push(ch);
        used += width;
    }
    out.push('…');
    out
}

fn label(text: &str, max: usize) -> String {
    let cleaned: String = text.chars().filter(|ch| !ch.is_control()).collect();
    truncate_utf16(&cleaned, max)
}

fn content(text: &str) -> String {
    if text.contains('\0') {
        text.replace('\0', "")
    } else {
        text.to_string()
    }
}

fn entry_tab(entry: &Entry) -> ContentTab {
    ContentTab {
        key: label(entry.key, MAX_TAB_KEY_UNITS),
        title: label(&format!("{} · 中文文档", entry_title(entry)), MAX_TAB_TITLE_UNITS),
        file_name: None,
        language: Some("markdown".to_string()),
        content: content(&card::render_page(entry)),
        read_only: true,
        actions: Vec::new(),
    }
}

fn directive_tab(directive: &Directive) -> ContentTab {
    ContentTab {
        key: label(&directive_id(directive), MAX_TAB_KEY_UNITS),
        title: label(
            &format!("{} 指令：{} · 中文文档", directive.file, directive.name),
            MAX_TAB_TITLE_UNITS,
        ),
        file_name: None,
        language: Some("markdown".to_string()),
        content: content(&gomod::markdown(directive)),
        read_only: true,
        actions: Vec::new(),
    }
}

fn document_tab(arg: &str) -> Result<ContentTab, Error> {
    if let Some(rest) = arg.strip_prefix("directive:") {
        let (file, name) = rest.split_once(':').ok_or_else(|| Error::NotFound(arg.to_string()))?;
        let directive = gomod::find(file, name).ok_or_else(|| Error::NotFound(arg.to_string()))?;
        return Ok(directive_tab(directive));
    }
    let entry = data::find_key(arg).ok_or_else(|| Error::NotFound(arg.to_string()))?;
    Ok(entry_tab(entry))
}

pub fn open_arg(arg: &str) -> Result<(), Error> {
    host::open_content_tab(&document_tab(arg)?)
}

pub fn run_search_command(_ctx: &Invocation) -> Result<Option<String>, Error> {
    let Some(query) = host::input("Go 中文文档：输入中文关键字或符号名", None)? else {
        return Ok(None);
    };
    let query = query.trim();
    if query.is_empty() {
        return Ok(None);
    }
    let (items, _) = search_items(query, MAX_PICK_RESULTS)?;
    if items.is_empty() {
        let _ = host::notify(
            NotificationLevel::Info,
            "Go 中文文档",
            "没有找到匹配的中文文档。",
        );
        return Ok(None);
    }
    let picks: Vec<PickItem> = items
        .iter()
        .filter_map(|item| {
            let key = item_arg(item)?;
            let mut pick = PickItem::new(key, &item.title);
            if let Some(description) = &item.description {
                if !description.is_empty() {
                    pick = pick.description(description);
                }
            }
            Some(pick)
        })
        .collect();
    let Some(key) = host::pick("Go 中文文档", &picks)? else {
        return Ok(None);
    };
    open_arg(&key)?;
    Ok(None)
}

impl SearchProvider for crate::GoChineseDocument {
    fn search(
        &mut self,
        category: &str,
        query: &str,
        limit: u32,
        _ctx: &Invocation,
    ) -> Result<SearchPage, Error> {
        if category != CATEGORY_ID {
            return Ok(SearchPage::default());
        }
        let (items, has_more) = search_items(query, limit)?;
        Ok(SearchPage { items, has_more })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn searches_chinese_documentation() {
        let (items, _) = search_items("写入标准输出", 10).expect("search");
        let print = items
            .iter()
            .find(|item| item.id == "fmt||Println")
            .expect("fmt.Println should match Chinese prose");
        assert!(print.title.contains("fmt.Println"), "{}", print.title);
        assert!(print.description.as_deref().unwrap_or("").contains("写入标准输出"));
        assert_eq!(
            print.target,
            SearchTarget::Command {
                id: COMMAND_OPEN.to_string(),
                arg: Some("fmt||Println".to_string()),
            }
        );
    }

    #[test]
    fn searches_multiple_terms_case_insensitively_and_ranks_symbols() {
        let (items, _) = search_items("println", 10).expect("search");
        assert!(!items.is_empty());
        assert_eq!(items[0].id, "fmt||Println");

        let (items, _) = search_items("os readfile 读取 文件", 10).expect("search");
        assert!(
            items.iter().any(|item| item.id == "os||ReadFile"),
            "missing os.ReadFile: {items:?}"
        );
    }

    #[test]
    fn respects_limits_and_returns_page_metadata() {
        let (items, has_more) = search_items("func", 3).expect("search");
        assert_eq!(items.len(), 3);
        assert!(has_more);

        let (items, has_more) = search_items("no-such-symbol-xyz", 10).expect("search");
        assert!(items.is_empty());
        assert!(!has_more);

        let (items, has_more) = search_items("", 10).expect("search");
        assert!(items.is_empty());
        assert!(!has_more);

        assert!(search_items(&"x".repeat(1025), 10).is_err());
    }

    #[test]
    fn searches_directive_documentation() {
        let (items, _) = search_items("模块路径", 10).expect("search");
        let directive = items
            .iter()
            .find(|item| item.id == "directive:go.mod:module")
            .expect("module directive should match");
        assert!(directive.title.contains("go.mod"), "{}", directive.title);
        assert!(directive.description.as_deref().unwrap_or("").contains("模块路径"));
        assert_eq!(
            directive.target,
            SearchTarget::Command {
                id: COMMAND_OPEN.to_string(),
                arg: Some("directive:go.mod:module".to_string()),
            }
        );
    }

    #[test]
    fn cleans_control_characters_from_descriptions() {
        let (items, _) = search_items("写入标准输出", 10).expect("search");
        for item in items {
            if let Some(description) = &item.description {
                assert!(!description.chars().any(char::is_control), "{description:?}");
                assert!(description.len() <= MAX_DESCRIPTION_BYTES);
            }
            assert!(item.title.len() <= MAX_TITLE_BYTES);
        }
    }

    #[test]
    fn opens_entries_and_directives_as_local_markdown_tabs() {
        let mock = MockHost::install();
        open_arg("fmt||Println").expect("open entry");
        open_arg("directive:go.mod:module").expect("open directive");
        assert!(mock.opened_urls().is_empty());
        assert!(open_arg("fmt||NoSuchSymbol").is_err());
        assert!(open_arg("url:https://go.dev/ref/mod").is_err());
        assert!(open_arg("directive:go.mod:no_such_directive").is_err());
    }

    #[test]
    fn builds_local_markdown_tabs_with_official_links() {
        let tab = document_tab("fmt||Println").expect("entry tab");
        assert_eq!(tab.key, "fmt||Println");
        assert!(tab.title.contains("fmt.Println"), "{}", tab.title);
        assert_eq!(tab.language.as_deref(), Some("markdown"));
        assert!(tab.read_only);
        assert!(tab.file_name.is_none());
        assert!(tab.actions.is_empty());
        assert!(tab.content.contains("写入标准输出"));
        assert!(tab
            .content
            .contains("[打开官网（pkg.go.dev）](https://pkg.go.dev/fmt#Println)"));

        let tab = document_tab("directive:go.mod:module").expect("directive tab");
        assert_eq!(tab.key, "directive:go.mod:module");
        assert!(tab.title.contains("go.mod"), "{}", tab.title);
        assert_eq!(tab.language.as_deref(), Some("markdown"));
        assert!(tab.read_only);
        assert!(tab.content.contains("模块路径"));
        assert!(tab
            .content
            .contains("[打开官网（Go 模块参考）](https://go.dev/ref/mod)"));
    }

    #[test]
    fn document_tabs_fit_host_limits() {
        let check = |tab: ContentTab| {
            let key_len = tab.key.encode_utf16().count();
            assert!((1..=MAX_TAB_KEY_UNITS).contains(&key_len), "{:?}", tab.key);
            assert!(!tab.key.chars().any(char::is_control), "{:?}", tab.key);
            let title_len = tab.title.encode_utf16().count();
            assert!((1..=MAX_TAB_TITLE_UNITS).contains(&title_len), "{:?}", tab.title);
            assert!(!tab.title.chars().any(char::is_control), "{:?}", tab.title);
            let language = tab.language.as_deref().unwrap_or("");
            assert!(language.len() <= 64);
            assert!(!language.chars().any(char::is_control));
            assert!(tab.content.encode_utf16().count() <= MAX_TAB_CONTENT_UNITS);
            assert!(!tab.content.contains('\0'));
        };
        for entry in ENTRIES {
            check(entry_tab(entry));
        }
        for directive in gomod::DIRECTIVES {
            check(directive_tab(directive));
        }
    }

    #[test]
    fn search_provider_answers_only_its_category() {
        let mock = MockHost::install();
        let mut plugin = crate::GoChineseDocument;
        let invocation = mock.invocation();
        let page = plugin
            .search(CATEGORY_ID, "写入标准输出", 5, &invocation)
            .expect("search");
        assert!(page.items.iter().any(|item| item.id == "fmt||Println"));
        assert!(page.items.len() <= 5);

        let other = plugin
            .search("other", "Println", 5, &invocation)
            .expect("search");
        assert!(other.items.is_empty());
    }
}
