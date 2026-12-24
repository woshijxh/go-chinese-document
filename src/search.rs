use crate::data::{self, Entry, Kind, ENTRIES};
use crate::hover::gomod::{self, Directive};
use openidea_plugin::host;
use openidea_plugin::search::{SearchItem, SearchPage, SearchProvider, SearchTarget};
use openidea_plugin::{Error, Invocation, NotificationLevel, PickItem};

pub const CATEGORY_ID: &str = "go-docs";
pub const COMMAND_OPEN: &str = "open";
pub const COMMAND_SEARCH: &str = "search";

const MAX_QUERY_BYTES: usize = 1024;
const MAX_RESULTS: usize = 100;
const MAX_PICK_RESULTS: u32 = 20;
const MAX_TITLE_BYTES: usize = 1024;
const MAX_DESCRIPTION_BYTES: usize = 1024;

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
                SearchItem {
                    id: format!("directive:{}:{}", directive.file, directive.name),
                    title: truncate_bytes(
                        &format!("{} 指令：{}", directive.file, directive.name),
                        MAX_TITLE_BYTES,
                    ),
                    description: Some(truncate_bytes(&description, MAX_DESCRIPTION_BYTES)),
                    target: SearchTarget::Command {
                        id: COMMAND_OPEN.to_string(),
                        arg: Some(format!("url:{}", directive.url)),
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

pub fn open_arg(arg: &str) -> Result<(), Error> {
    if let Some(url) = arg.strip_prefix("url:") {
        return host::open_url(url);
    }
    let entry = data::find_key(arg).ok_or_else(|| Error::NotFound(arg.to_string()))?;
    host::open_url(entry.url)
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
    fn opens_entries_and_urls_through_the_host() {
        let mock = MockHost::install();
        open_arg("fmt||Println").expect("open entry");
        open_arg("url:https://go.dev/ref/mod").expect("open url");
        assert_eq!(
            mock.opened_urls(),
            ["https://pkg.go.dev/fmt#Println", "https://go.dev/ref/mod"]
        );
        assert!(open_arg("fmt||NoSuchSymbol").is_err());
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
