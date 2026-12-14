//! Project `.openidea/settings.toml` sync for gopls' `features` override.
//! Enabling the toggle removes `hover`; disabling restores only the lines this
//! plugin wrote. Adapted from XY-JX/chinese-php-document-openidea (MIT).

pub const GO_SERVERS: &[&str] = &["gopls"];

/// 除 `hover` 外的全部语言服务器功能（OpenIDEA caps.rs 的权威列表）。
pub const FEATURES_WITHOUT_HOVER: &[&str] = &[
    "completion", "inline-completion", "signature-help",
    "definition", "declaration", "type-definition", "implementation", "references",
    "document-highlight", "document-symbol", "workspace-symbol",
    "code-action", "code-lens", "rename", "formatting",
    "inlay-hint", "semantic-tokens", "document-link",
    "call-hierarchy", "type-hierarchy", "folding-range", "selection-range", "diagnostics",
];

const MARKER: &str = "# local.go-chinese-document:hide-lsp-hover";
const BACKUP_PREFIX: &str = "# local.go-chinese-document:prev-features ";
const BACKUP_PREFIX_PIPE: &str = "# local.go-chinese-document:prev-features | ";

fn features_line(values: &[String]) -> String {
    let items = values.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(", ");
    format!("features = [{items}] {MARKER}")
}

fn full_features() -> Vec<String> {
    FEATURES_WITHOUT_HOVER.iter().map(|f| (*f).to_string()).collect()
}

fn full_features_line() -> String {
    features_line(&full_features())
}

/// Parses the existing `features` array so enabling keeps the user's whitelist.
/// An empty array means "all features" to the host and is expanded to the full
/// list minus `hover`.
fn features_without_hover(existing: &[String]) -> Result<Vec<String>, String> {
    if existing.is_empty() {
        return Ok(full_features());
    }
    let next: Vec<String> = existing.iter().filter(|feature| feature.as_str() != "hover").cloned().collect();
    if next.len() == existing.len() {
        return Ok(existing.to_vec());
    }
    if next.is_empty() {
        return Err(
            "当前 gopls features 只启用了 hover；宿主把空列表视为全部功能，无法安全地只隐藏 hover，请手动调整"
                .into(),
        );
    }
    Ok(next)
}

fn existing_features(lines: &[String], start: usize, end: usize) -> Result<Vec<String>, String> {
    let joined = lines[start..=end].join("\n");
    let eq = joined.find('=').ok_or_else(|| "features 行缺少 =".to_string())?;
    let value = joined[eq + 1..].trim();
    let parsed: toml::Value = toml::from_str(&format!("v = {value}"))
        .map_err(|error| format!("无法解析 features 值：{error}"))?;
    let array = parsed
        .get("v")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| "features 必须是数组".to_string())?;
    array
        .iter()
        .map(|value| value.as_str().map(str::to_string).ok_or_else(|| "features 必须是字符串数组".to_string()))
        .collect()
}

fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

/// 表头的规范化键：`[languageServers."gopls"]` → `languageServers.gopls`。
/// 表头/键的规范化名：剥引号与空白后 `[languageServers . "gopls"]`
/// 与 `[languageServers.gopls]` 等价。
fn normalize_key(inner: &str) -> String {
    inner.chars().filter(|c| !c.is_whitespace() && *c != '"' && *c != '\'').collect()
}

fn header_key(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') { return None; }
    let close = trimmed.find(']')?;
    Some(normalize_key(&trimmed[1..close]))
}

/// 行是否为 `features` 键（含 `"features"` / `'features'` 等价引号键）。
fn is_features_key(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with('#') { return false; }
    let Some(eq) = trimmed.find('=') else { return false; };
    normalize_key(trimmed[..eq].trim()) == "features"
}

/// 检测无法安全改写的 languageServers 布局（点号键、行内表、表数组）。
/// 命中时返回说明；调用方应保持原文件不变。
fn detect_unsupported(lines: &[String]) -> Option<String> {
    let mut depth = 0i32;
    let mut in_str: Option<(char, bool)> = None;
    let mut section = String::new();
    for line in lines {
        let trimmed = line.trim();
        let bare = trimmed.split('#').next().unwrap_or("").trim();
        if depth == 0 && in_str.is_none() {
            if let Some(key) = header_key(line) {
                if trimmed.starts_with("[[") && key.contains("languageServers") {
                    return Some("languageServers 使用了表数组（[[…]]）布局".into());
                }
                section = key;
            } else if !bare.is_empty() && !bare.starts_with('[') {
                let eq = bare.find('=').unwrap_or(bare.len());
                let key = normalize_key(bare[..eq].trim());
                if key == "languageServers" || key.starts_with("languageServers.")
                    || (section == "languageServers"
                        && GO_SERVERS.iter().any(|s| key == *s || key.starts_with(&format!("{s}.")))) {
                    return Some(format!("languageServers 使用了点号键或行内表布局（{bare}）"));
                }
            }
        }
        // 更新字符串/括号状态（支持三引号多行字符串）。
        let chars: Vec<char> = line.chars().collect();
        let mut j = 0;
        while j < chars.len() {
            let c = chars[j];
            if let Some((quote, triple)) = in_str {
                if triple {
                    if c == quote && chars.get(j + 1) == Some(&quote) && chars.get(j + 2) == Some(&quote) {
                        in_str = None;
                        j += 3;
                        continue;
                    }
                    j += 1;
                    continue;
                }
                if c == '\\' && quote == '"' { j += 2; continue; }
                if c == quote { in_str = None; }
                j += 1;
                continue;
            }
            match c {
                '#' => break,
                '"' | '\'' => {
                    let triple = chars.get(j + 1) == Some(&c) && chars.get(j + 2) == Some(&c);
                    in_str = Some((c, triple));
                    j += if triple { 3 } else { 1 };
                }
                '[' | '{' => { depth += 1; j += 1; }
                ']' | '}' => { depth -= 1; j += 1; }
                _ => j += 1,
            }
        }
    }
    None
}

/// 每行行首是否处于多行值（数组续行、多行字符串）内部：这类行不是表头/键，禁止改写。
fn continuation_flags<'a, I: IntoIterator<Item = &'a str>>(lines: I) -> Vec<bool> {
    let mut flags = Vec::new();
    let mut in_str: Option<(char, bool)> = None;
    let mut depth = 0i32;
    for line in lines {
        flags.push(in_str.is_some() || depth > 0);
        let chars: Vec<char> = line.chars().collect();
        let mut j = 0;
        while j < chars.len() {
            let c = chars[j];
            if let Some((quote, triple)) = in_str {
                if triple {
                    if c == quote && chars.get(j + 1) == Some(&quote) && chars.get(j + 2) == Some(&quote) {
                        in_str = None;
                        j += 3;
                    } else {
                        j += 1;
                    }
                    continue;
                }
                if c == '\\' && quote == '"' { j += 2; continue; }
                if c == quote { in_str = None; }
                j += 1;
                continue;
            }
            match c {
                '#' => break,
                '"' | '\'' => {
                    let triple = chars.get(j + 1) == Some(&c) && chars.get(j + 2) == Some(&c);
                    in_str = Some((c, triple));
                    j += if triple { 3 } else { 1 };
                }
                '[' | '{' => { depth += 1; j += 1; }
                ']' | '}' => { depth -= 1; j += 1; }
                _ => j += 1,
            }
        }
    }
    flags
}

fn section_bounds(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let want = format!("languageServers.{name}");
    let flags = continuation_flags(lines.iter().copied());
    let mut start = None;
    for (i, line) in lines.iter().enumerate() {
        if flags[i] { continue; }
        let trimmed = line.trim();
        match start {
            None => {
                if header_key(trimmed).as_deref() == Some(want.as_str()) { start = Some(i); }
            }
            Some(begin) => {
                if is_header(trimmed) { return Some((begin, i)); }
            }
        }
    }
    start.map(|s| (s, lines.len()))
}

/// `key = value` 语句的完整值跨行范围，返回结束行下标（数组/行内表整块计一个值）。
/// 值为空或未闭合（畸形输入）时返回 None，调用方必须放弃改写而不是吞掉后文。
fn value_span_end(lines: &[String], start: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str: Option<(char, bool)> = None;
    let mut begun = false;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let chars: Vec<char> = line.chars().collect();
        let mut j = 0;
        if i == start
            && let Some(eq) = line.find('=') { j = line[..eq].chars().count() + 1; }
        while j < chars.len() {
            let c = chars[j];
            if let Some((quote, triple)) = in_str {
                if triple {
                    if c == quote && chars.get(j + 1) == Some(&quote) && chars.get(j + 2) == Some(&quote) {
                        in_str = None;
                        j += 3;
                    } else {
                        j += 1;
                    }
                    continue;
                }
                if c == '\\' && quote == '"' { j += 2; continue; }
                if c == quote { in_str = None; }
                j += 1;
                continue;
            }
            match c {
                '#' => break,
                '"' | '\'' => {
                    let triple = chars.get(j + 1) == Some(&c) && chars.get(j + 2) == Some(&c);
                    in_str = Some((c, triple));
                    begun = true;
                    j += if triple { 3 } else { 1 };
                }
                '[' | '{' => { depth += 1; begun = true; j += 1; }
                ']' | '}' => { depth -= 1; begun = true; j += 1; }
                c if c.is_whitespace() => j += 1,
                _ => { begun = true; j += 1; }
            }
        }
        if begun && depth <= 0 && in_str.is_none() { return Some(i); }
        // 值必须在同一行开始（TOML 规则）；空值视为畸形，不得吞掉后文。
        if i == start && !begun { return None; }
    }
    None
}

/// 写入前用真正的 TOML 解析器校验完整输出：重复键/表（含引号与空白等价形）、
/// 语法错误（悬挂续行等）都会被拒绝，调用方不得写入非法结果。
pub fn validate_toml(text: &str) -> Result<(), String> {
    toml::from_str::<toml::Value>(text).map(|_| ()).map_err(|error| error.to_string())
}
fn upsert(lines: &mut Vec<String>, name: &str) -> Result<bool, String> {
    let snapshot: Vec<&str> = lines.iter().map(String::as_str).collect();
    let flags = continuation_flags(snapshot.iter().copied());
    let mut changed = false;
    match section_bounds(&snapshot, name) {
        Some((start, end)) => {
            let mut handled = false;
            for i in (start + 1)..end {
                if flags[i] { continue; }
                let trimmed = lines[i].trim();
                if !is_features_key(&lines[i]) { continue; }
                let value_end = value_span_end(lines, i).ok_or_else(||
                    format!("{name} 的 features 值为空或未闭合，已保持原文件不变"))?;
                if trimmed.contains(MARKER) {
                    handled = true;
                    break;
                }
                let existing = existing_features(lines, i, value_end)?;
                let next = features_without_hover(&existing)?;
                if next != existing {
                    let original: Vec<String> = lines[i..=value_end].to_vec();
                    let mut replacement: Vec<String> = original.iter()
                        .map(|l| format!("{BACKUP_PREFIX}| {l}"))
                        .collect();
                    replacement.push(features_line(&next));
                    lines.splice(i..=value_end, replacement);
                    changed = true;
                }
                handled = true;
                break;
            }
            if !handled {
                let mut at = end;
                while at > start + 1 && lines[at - 1].trim().is_empty() { at -= 1; }
                lines.insert(at, full_features_line());
                changed = true;
            }
        }
        None => {
            if lines.iter().any(|l| {
                let bare = l.trim().split('#').next().unwrap_or("").trim();
                bare.starts_with(&format!("{name} ="))
            }) {
                return Err(format!(
                    "{name} 以行内表配置，请在 设置 › 语言和框架 › 语言服务器 中手动去掉 hover"
                ));
            }
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[languageServers.{name}] {MARKER}"));
            lines.push(full_features_line());
            changed = true;
        }
    }
    Ok(changed)
}

fn remove(lines: &mut Vec<String>, name: &str) -> bool {
    let mut changed = false;
    {
        let snapshot: Vec<&str> = lines.iter().map(String::as_str).collect();
        let flags = continuation_flags(snapshot.iter().copied());
        let Some((start, end)) = section_bounds(&snapshot, name) else { return false; };
        let mut i = start + 1;
        while i < end.min(lines.len()) {
            let trimmed = lines[i].trim();
            if !flags[i] && is_features_key(&lines[i]) && trimmed.contains(MARKER) {
                // 先收集并移除上方的备份注释（新格式逐行 | 前缀；兼容旧的单行格式）。
                let mut backup: Vec<String> = Vec::new();
                while i > start + 1 {
                    let previous = lines[i - 1].trim();
                    if let Some(rest) = previous.strip_prefix(BACKUP_PREFIX_PIPE) {
                        backup.insert(0, rest.to_string());
                        lines.remove(i - 1);
                        i -= 1;
                    } else if let Some(rest) = previous.strip_prefix(BACKUP_PREFIX) {
                        backup.insert(0, rest.to_string());
                        lines.remove(i - 1);
                        i -= 1;
                    } else {
                        break;
                    }
                }
                // 备份行移除后重新计算值跨度，用备份原文整块还原（无备份则整块删除）。
                let value_end = value_span_end(lines, i).unwrap_or(i);
                lines.splice(i..=value_end, backup);
                changed = true;
                break;
            }
            i += 1;
        }
    }
    // 本插件整节追加的空壳（节头带标记且节内只剩空行）一并撤掉，还原用户原文件。
    if changed {
        let snapshot: Vec<&str> = lines.iter().map(String::as_str).collect();
        if let Some((start, end)) = section_bounds(&snapshot, name)
            && lines[start].contains(MARKER)
                && lines[start + 1..end].iter().all(|line| line.trim().is_empty()) {
                let mut from = start;
                if from > 0 && lines[from - 1].trim().is_empty() { from -= 1; }
                lines.drain(from..end);
            }
    }
    changed
}

/// 按开关更新 settings.toml 文本；返回 (新文本, 是否变化)。写前校验，绝不产出非法 TOML。
pub fn apply_hide_lsp(toml: &str, hide: bool) -> Result<(String, bool), String> {
    let mut lines: Vec<String> = toml.lines().map(str::to_string).collect();
    if let Some(problem) = detect_unsupported(&lines) {
        return Err(format!("检测到不支持的设置布局（{problem}），已保持原文件不变；请在 设置 › 语言和框架 › 语言服务器 中手动调整 hover。"));
    }
    let mut changed = false;
    for server in GO_SERVERS {
        changed |= if hide { upsert(&mut lines, server)? } else { remove(&mut lines, server) };
    }
    // 保留原文件的换行风格（CRLF/LF）。
    let eol = if toml.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = lines.join(eol);
    if !out.is_empty() && !out.ends_with(eol) { out.push_str(eol); }
    if changed {
        validate_toml(&out).map_err(|problem| format!("改写后的设置不合法，已放弃写入：{problem}"))?;
    }
    Ok((out, changed))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enable_on_empty_file_appends_all_servers() {
        let (out, changed) = apply_hide_lsp("", true).unwrap();
        assert!(changed);
        for server in GO_SERVERS {
            assert!(out.contains(&format!("[languageServers.{server}]")));
        }
        assert!(out.contains(MARKER));
        assert!(!FEATURES_WITHOUT_HOVER.contains(&"hover"));
        validate_toml(&out).unwrap();
    }

    #[test]
    fn enable_inserts_into_existing_section_and_keeps_other_keys() {
        let input = "[languageServers.gopls]\nenabled = true\n\n[editor]\nfontSize = 14\n";
        let (out, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(changed);
        let gopls = &out[..out.find("[editor]").unwrap()];
        assert!(gopls.contains("enabled = true"));
        assert!(gopls.contains(&full_features_line()));
        assert!(out.contains("fontSize = 14"));
    }

    #[test]
    fn enable_replaces_unmarked_features_with_backup_and_disable_restores() {
        let input = "[languageServers.gopls]\nfeatures = [\"completion\", \"hover\"]\n";
        let (enabled, _) = apply_hide_lsp(input, true).unwrap();
        assert!(enabled.contains(BACKUP_PREFIX), "应备份用户原有 features");
        assert!(enabled.contains(&features_line(&["completion".to_string()])));
        assert!(!enabled.contains("diagnostics"), "不得重新启用用户未启用的功能");
        validate_toml(&enabled).unwrap();
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim());
    }

    #[test]
    fn enable_expands_an_empty_features_array_to_all_minus_hover() {
        let input = "[languageServers.gopls]\nfeatures = []\n";
        let (enabled, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(changed);
        assert!(enabled.contains(&full_features_line()));
        assert!(!enabled.contains("\"hover\""));
        validate_toml(&enabled).unwrap();
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim());
    }

    #[test]
    fn enable_rejects_a_hover_only_whitelist() {
        let input = "[languageServers.gopls]\nfeatures = [\"hover\"]\n";
        assert!(apply_hide_lsp(input, true).is_err(), "空列表在宿主语义下是全部功能，不能误写");
    }

    #[test]
    fn enable_is_a_noop_when_hover_is_already_absent() {
        let input = "[languageServers.gopls]\nfeatures = [\"completion\"]\n";
        let (out, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(!changed);
        assert_eq!(out.trim(), input.trim());
    }

    #[test]
    fn disable_removes_only_our_lines() {
        let input = "[languageServers.gopls]\n\n[editor]\nfontSize = 14\n";
        let (enabled, _) = apply_hide_lsp(input, true).unwrap();
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert!(!disabled.contains(MARKER));
        assert!(disabled.contains("fontSize = 14"));
        assert!(disabled.contains("[languageServers.gopls]"));
    }

    #[test]
    fn idempotent_enable_reports_no_change() {
        let (once, _) = apply_hide_lsp("", true).unwrap();
        let (twice, changed) = apply_hide_lsp(&once, true).unwrap();
        assert!(!changed);
        assert_eq!(once, twice);
    }

    #[test]
    fn inline_table_conflict_is_reported() {
        let input = "[languageServers]\ngopls = { enabled = true }\n";
        assert!(apply_hide_lsp(input, true).is_err());
    }

    #[test]
    fn enable_rewrites_multiline_features_value_whole() {
        let input = "[languageServers.gopls]\nfeatures = [\n  \"completion\",\n  \"hover\",\n]\nenabled = true\n";
        let (enabled, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(changed);
        validate_toml(&enabled).expect("改写后应是合法 TOML");
        assert!(!enabled.lines().any(|l| l.trim() == "\"hover\","), "不应残留裸数组续行");
        assert!(enabled.contains("completion"), "备份应保留用户原有 features");
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim(), "关闭后应整块还原原文");
    }

    #[test]
    fn enable_updates_quoted_table_header_in_place() {
        let input = "[languageServers.\"gopls\"]\nenabled = true\n\n[editor]\nfontSize = 17\n";
        let (enabled, _) = apply_hide_lsp(input, true).unwrap();
        validate_toml(&enabled).expect("引号表头就地更新，不得追加重复表");
        assert!(enabled.contains("fontSize = 17"), "无关设置必须保留");
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim());
    }

    #[test]
    fn validator_catches_orphans_and_duplicate_tables() {
        let orphan = "# local.go-chinese-document:prev-features features = [\n\"completion\",\n]\nfeatures = [] # local.go-chinese-document:hide-lsp-hover\n";
        assert!(validate_toml(orphan).is_err(), "应识别被截断数组的悬挂续行");
        assert!(validate_toml("[a]\nx = 1\n[a]\ny = 2\n").is_err(), "应识别重复表");
        assert!(validate_toml("[languageServers.\"gopls\"]\nx = 1\n[languageServers.gopls]\ny = 2\n").is_err(), "引号与裸键视为同表");
        assert!(validate_toml("[a]\nfeatures = [\n \"x\",\n]\n[[b]]\nx = 1\n[[b]]\ny = 2\n").is_ok(), "多行数组与表数组合法");
    }

    #[test]
    fn disable_restores_old_single_line_backup_format() {
        let input = "[languageServers.gopls]\n# local.go-chinese-document:prev-features features = [\"a\", \"hover\"]\nfeatures = [] # local.go-chinese-document:hide-lsp-hover\n";
        let (disabled, changed) = apply_hide_lsp(input, false).unwrap();
        assert!(changed);
        assert!(disabled.contains("features = [\"a\", \"hover\"]"), "旧单行备份也应可还原");
        assert!(!disabled.contains(MARKER));
    }

    #[test]
    fn enable_replaces_quoted_features_key_in_place() {
        let input = "[languageServers.gopls]\n\"features\" = [\"completion\", \"hover\"]\n";
        let (enabled, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(changed);
        validate_toml(&enabled).expect("引号键整值替换后必须合法");
        assert!(!enabled.lines().any(|l| l.trim().starts_with("\"features\"")), "引号键应被整行替换，不得追加同名键");
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim(), "关闭后还原原始引号键写法");
    }

    #[test]
    fn enable_updates_spaced_dotted_header_in_place() {
        let input = "[languageServers . gopls]\nfeatures = [\"completion\", \"hover\"]\n";
        let (enabled, _) = apply_hide_lsp(input, true).unwrap();
        validate_toml(&enabled).expect("空格点号表头就地更新，不得追加重复表");
        assert_eq!(enabled.matches("[languageServers").count(), GO_SERVERS.len(), "只应有一个 gopls 服务器表");
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim(), input.trim());
    }

    #[test]
    fn unsupported_layouts_are_left_unchanged() {
        for input in [
            "languageServers.gopls.features = [\"hover\"]\n[editor]\nfontSize = 17\n",
            "[[languageServers]]\nname = \"x\"\n",
            "[languageServers]\n\"gopls\" = { enabled = true }\n",
        ] {
            assert!(apply_hide_lsp(input, true).is_err(), "应拒绝并保持原文件不变：{input}");
        }
    }

    #[test]
    fn validator_requires_real_parse_consistency() {
        assert!(validate_toml("[a]\nfeatures = [1]\n\"features\" = [2]\n").is_err(), "语义重复键");
        assert!(validate_toml("[a . b]\nx = 1\n[a.b]\ny = 2\n").is_err(), "空白点号等价重复表");
    }

    #[test]
    fn multiline_string_contents_are_not_treated_as_tables() {
        let input = "[editor]\nnote = \"\"\"\n[languageServers.gopls]\n\"\"\"\nfontSize = 17\n";
        let (enabled, changed) = apply_hide_lsp(input, true).unwrap();
        assert!(changed, "真实表应正常追加");
        validate_toml(&enabled).unwrap();
        assert!(enabled.contains("[languageServers.gopls]\n\"\"\""), "字符串内容不得被改写");
        assert!(enabled.contains("fontSize = 17"));
        assert!(enabled.trim_end().ends_with(&full_features_line()), "新表应追加在文件末尾");
    }

    #[test]
    fn crlf_files_keep_their_line_endings() {
        let input = "[languageServers.gopls]\r\nfeatures = [\"completion\", \"hover\"]\r\n";
        let (enabled, _) = apply_hide_lsp(input, true).unwrap();
        assert!(enabled.contains("\r\n"), "CRLF 风格应保留");
        let (disabled, changed) = apply_hide_lsp(&enabled, false).unwrap();
        assert!(changed);
        assert_eq!(disabled.trim_end(), input.trim_end());
    }

    #[test]
    fn equivalent_toml_spellings_round_trip() {
        let headers = [
            "[languageServers.gopls]",
            "[languageServers.\"gopls\"]",
            "[languageServers.'gopls']",
            "[languageServers . gopls]",
            "[\"languageServers\".gopls]",
            "[ languageServers . \"gopls\" ]",
        ];
        let keys = [
            "features = [\"completion\", \"hover\"]",
            "\"features\" = [\"completion\", \"hover\"]",
            "'features' = [\"completion\", \"hover\"]",
            "features=[\"completion\", \"hover\"]",
        ];
        for header in headers {
            for key in keys {
                let input = format!("{header}\n{key}\n");
                let (enabled, changed) = apply_hide_lsp(&input, true)
                    .unwrap_or_else(|e| panic!("enable 失败：{input} => {e}"));
                assert!(changed, "未生效：{input}");
                validate_toml(&enabled).unwrap_or_else(|e| panic!("输出非法：{input} => {e}"));
                let (disabled, changed) = apply_hide_lsp(&enabled, false)
                    .unwrap_or_else(|e| panic!("disable 失败：{input} => {e}"));
                assert!(changed);
                assert_eq!(disabled.trim(), input.trim(), "往返不一致：{input}");
            }
        }
    }

    #[test]
    fn malformed_features_values_do_not_eat_the_file() {
        for input in [
            "[languageServers.gopls]\nfeatures = \nfontSize = 17\n",
            "[languageServers.gopls]\nfeatures = [\n  \"hover\",\nfontSize = 17\n",
        ] {
            assert!(apply_hide_lsp(input, true).is_err(), "畸形值必须拒绝改写：{input}");
        }
    }
}