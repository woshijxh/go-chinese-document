use crate::data::{self, Entry, Kind};
use crate::hover::imports::{self, Import};
use crate::hover::lexer::{Lexed, Token, TokenKind};

const MAX_INFER_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
struct TypeRefOwned {
    pkg: String,
    name: String,
    ptr: bool,
    containers: u8,
}

impl TypeRefOwned {
    fn named(pkg: &str, name: &str, ptr: bool) -> Self {
        Self { pkg: pkg.to_string(), name: name.to_string(), ptr, containers: 0 }
    }
}

fn entry_depth(entry: &Entry) -> u8 {
    data::container_depth(entry)
}

fn field_reference(entry: &Entry) -> Option<TypeRefOwned> {
    let target = entry.var_type?;
    Some(TypeRefOwned {
        pkg: target.pkg.to_string(),
        name: target.name.to_string(),
        ptr: target.ptr,
        containers: entry_depth(entry),
    })
}

enum Receiver {
    Package(String),
    Type(TypeRefOwned),
}

fn named_receiver(receiver: Receiver) -> Option<Receiver> {
    match receiver {
        Receiver::Type(reference) if reference.containers != 0 => None,
        other => Some(other),
    }
}

pub fn resolve(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    at: usize,
) -> Option<&'static Entry> {
    if lexed.in_skipped(at) {
        return None;
    }
    let index = lexed.identifier_at(at)?;
    let token = lexed.tokens[index];

    if index > 0 && lexed.tokens[index - 1].kind == TokenKind::Dot {
        let receiver = parse_receiver(lexed, import_list, index - 1, 0)?;
        return match receiver {
            Receiver::Package(pkg) => data::find(&pkg, "", token.text),
            Receiver::Type(reference) => data::find(&reference.pkg, &reference.name, token.text),
        };
    }

    if lexed.tokens.get(index + 1).is_some_and(|next| next.kind == TokenKind::Colon) {
        if let Some(brace) = enclosing_open_brace(&lexed.tokens, index) {
            if let Some(start) = type_start_before(&lexed.tokens, brace) {
                return infer_type_expr(&lexed.tokens, import_list, start, brace)
                    .and_then(|(reference, _)| data::find(&reference.pkg, &reference.name, token.text));
            }
        }
    }

    if is_locally_declared(&lexed.tokens, token.text, index) {
        return None;
    }
    if lexed.tokens.get(index + 1).is_some_and(|next| next.kind == TokenKind::Dot) {
        if let Some(path) = imports::package_path(import_list, token.text) {
            return data::package(path);
        }
    }
    if let Some(entry) = data::builtin(token.text) {
        return Some(entry);
    }
    let mut found = None;
    for import in import_list.iter().filter(|import| import.alias == ".") {
        if let Some(entry) = data::find(&import.path, "", token.text) {
            if found.is_some() {
                return None;
            }
            found = Some(entry);
        }
    }
    found
}

fn parse_receiver(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    dot: usize,
    depth: usize,
) -> Option<Receiver> {
    if depth > MAX_INFER_DEPTH || dot == 0 {
        return None;
    }
    let tokens = &lexed.tokens;
    let last = tokens[dot - 1];
    match last.kind {
        TokenKind::Ident => {
            if dot >= 3 && tokens[dot - 2].kind == TokenKind::Dot && tokens[dot - 3].kind == TokenKind::Ident {
                let first = tokens[dot - 3];
                let second = last;
                if let Some(path) = imports::package_path(import_list, first.text) {
                    if is_locally_declared(tokens, first.text, dot - 3) {
                        return None;
                    }
                    if let Some(entry) = data::find(path, "", second.text) {
                        return match entry.kind {
                            Kind::Type | Kind::Builtin => {
                                Some(Receiver::Type(TypeRefOwned::named(path, second.text, false)))
                            }
                            Kind::Var => entry.var_type.map(|reference| {
                                Receiver::Type(TypeRefOwned::named(reference.pkg, reference.name, reference.ptr))
                            }),
                            _ => None,
                        };
                    }
                }
                if let Some(reference) = infer_field_chain(lexed, import_list, dot - 1, depth) {
                    return named_receiver(Receiver::Type(reference));
                }
                return None;
            }
            if dot >= 2 && tokens[dot - 2].kind == TokenKind::Dot {
                if let Some(reference) = infer_expr_type(lexed, import_list, dot - 1, depth + 1) {
                    return named_receiver(Receiver::Type(reference));
                }
                return None;
            }
            named_receiver(parse_ident_receiver(lexed, import_list, dot - 1, depth)?)
        }
        TokenKind::RParen => {
            let close = dot - 1;
            let open = matching_open(tokens, close, TokenKind::LParen, TokenKind::RParen)?;
            if open > 0 && tokens[open - 1].kind == TokenKind::Dot {
                let (reference, _) = infer_type_expr(tokens, import_list, open + 1, close)?;
                return named_receiver(Receiver::Type(reference));
            }
            if open > 0 && tokens[open - 1].kind == TokenKind::Ident {
                if let Some(reference) = infer_call_result(lexed, import_list, open, depth) {
                    return named_receiver(Receiver::Type(reference));
                }
            }
            if open >= 3
                && tokens[open - 1].kind == TokenKind::Ident
                && tokens[open - 2].kind == TokenKind::Dot
                && tokens[open - 3].kind == TokenKind::Ident
            {
                let first = tokens[open - 3];
                let second = tokens[open - 1];
                if let Some(path) = imports::package_path(import_list, first.text) {
                    if is_locally_declared(tokens, first.text, open - 3) {
                        return None;
                    }
                    if let Some(entry) = data::find(path, "", second.text) {
                        return match entry.kind {
                            Kind::Func | Kind::Method => {
                                entry.results.first().and_then(result_type).map(Receiver::Type)
                            }
                            Kind::Type | Kind::Builtin => {
                                Some(Receiver::Type(TypeRefOwned::named(path, second.text, false)))
                            }
                            _ => None,
                        };
                    }
                }
                return None;
            }
            if open >= 1 && tokens[open - 1].kind == TokenKind::Ident && tokens[open - 1].text == "new" {
                let (mut reference, _) = infer_type_expr(tokens, import_list, open + 1, close)?;
                reference.ptr = true;
                return named_receiver(Receiver::Type(reference));
            }
            None
        }
        TokenKind::RBrace => {
            let close = dot - 1;
            let open = matching_open(tokens, close, TokenKind::LBrace, TokenKind::RBrace)?;
            let mut start = open;
            if start > 0 && tokens[start - 1].kind == TokenKind::RBracket {
                let bracket = matching_open(tokens, start - 1, TokenKind::LBracket, TokenKind::RBracket)?;
                start = bracket;
            }
            if start > 0 && tokens[start - 1].kind == TokenKind::Ident {
                start -= 1;
                if start >= 2 && tokens[start - 1].kind == TokenKind::Dot && tokens[start - 2].kind == TokenKind::Ident {
                    start -= 2;
                }
                if start > 0 && matches!(tokens[start - 1].kind, TokenKind::Amp | TokenKind::Star) {
                    start -= 1;
                }
                let (reference, _) = infer_type_expr(tokens, import_list, start, open)?;
                return named_receiver(Receiver::Type(reference));
            }
            None
        }
        TokenKind::RBracket => {
            let reference = infer_expr_type(lexed, import_list, dot - 1, depth + 1)?;
            return named_receiver(Receiver::Type(reference));
        }
        _ => None,
    }
}

/// Infers the type of a simple selector chain `a.b.c` whose last identifier is
/// at `end`. Only fields carry the chain: every step after the first must be a
/// documented field with a resolvable type.
fn infer_field_chain(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    end: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    let tokens = &lexed.tokens;
    let mut names = Vec::new();
    let mut i = end;
    loop {
        if tokens[i].kind != TokenKind::Ident {
            return None;
        }
        names.push(i);
        if i >= 2 && tokens[i - 1].kind == TokenKind::Dot && tokens[i - 2].kind == TokenKind::Ident {
            i -= 2;
        } else {
            break;
        }
    }
    names.reverse();
    let first = *names.first()?;
    let mut reference = match parse_ident_receiver(lexed, import_list, first, depth)? {
        Receiver::Type(reference) => reference,
        Receiver::Package(_) => return None,
    };
    let last_name = *names.last()?;
    for &index in &names[1..] {
        if reference.containers != 0 {
            return None;
        }
        let entry = data::find(&reference.pkg, &reference.name, tokens[index].text)?;
        if entry.kind != Kind::Field {
            return None;
        }
        if entry_depth(entry) > 0 && index != last_name {
            return None;
        }
        reference = field_reference(entry)?;
    }
    Some(reference)
}

/// The result type of a package function or method call whose `(` is at `open`.
fn infer_call_result(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    open: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    if open == 0 || depth > MAX_INFER_DEPTH {
        return None;
    }
    let tokens = &lexed.tokens;
    let name_index = open - 1;
    if tokens[name_index].kind != TokenKind::Ident || name_index < 2 || tokens[name_index - 1].kind != TokenKind::Dot {
        return None;
    }
    let name = tokens[name_index].text;
    let receiver_end = name_index - 2;
    if tokens[receiver_end].kind == TokenKind::Ident {
        let first = tokens[receiver_end].text;
        if let Some(path) = imports::package_path(import_list, first) {
            if is_locally_declared(tokens, first, receiver_end) {
                return None;
            }
            let entry = data::find(path, "", name)?;
            return match entry.kind {
                Kind::Func | Kind::Method => entry.results.first().and_then(result_type),
                Kind::Type | Kind::Builtin => Some(TypeRefOwned::named(path, name, false)),
                _ => None,
            };
        }
    }
    let receiver = infer_expr_type(lexed, import_list, receiver_end, depth + 1)?;
    if receiver.containers != 0 {
        return None;
    }
    let entry = data::find(&receiver.pkg, &receiver.name, name)?;
    if entry.kind != Kind::Method {
        return None;
    }
    entry.results.first().and_then(result_type)
}

/// Infers the static type of a value expression ending at `end`: identifiers,
/// selectors, package variables, composite literals, call results, and indexed
/// containers.
fn infer_expr_type(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    end: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    if depth > MAX_INFER_DEPTH {
        return None;
    }
    let tokens = &lexed.tokens;
    match tokens[end].kind {
        TokenKind::RBracket => {
            let open = matching_open(tokens, end, TokenKind::LBracket, TokenKind::RBracket)?;
            if open == 0 {
                return None;
            }
            let mut reference = infer_expr_type(lexed, import_list, open - 1, depth + 1)?;
            if reference.containers == 0 {
                return None;
            }
            reference.containers -= 1;
            Some(reference)
        }
        TokenKind::RParen => {
            let open = matching_open(tokens, end, TokenKind::LParen, TokenKind::RParen)?;
            if open == 0 {
                return None;
            }
            if tokens[open - 1].kind == TokenKind::Ident {
                if let Some(reference) = infer_call_result(lexed, import_list, open, depth + 1) {
                    return Some(reference);
                }
                if tokens[open - 1].text == "new" {
                    let (mut reference, _) = infer_type_expr(tokens, import_list, open + 1, end)?;
                    reference.ptr = true;
                    return Some(reference);
                }
            }
            None
        }
        TokenKind::RBrace => {
            let open = matching_open(tokens, end, TokenKind::LBrace, TokenKind::RBrace)?;
            let mut start = open;
            if start > 0 && tokens[start - 1].kind == TokenKind::RBracket {
                let bracket = matching_open(tokens, start - 1, TokenKind::LBracket, TokenKind::RBracket)?;
                start = bracket;
            }
            if start > 0 && tokens[start - 1].kind == TokenKind::Ident {
                start -= 1;
                if start >= 2
                    && tokens[start - 1].kind == TokenKind::Dot
                    && tokens[start - 2].kind == TokenKind::Ident
                {
                    start -= 2;
                }
                if start > 0 && matches!(tokens[start - 1].kind, TokenKind::Amp | TokenKind::Star) {
                    start -= 1;
                }
                let (reference, _) = infer_type_expr(tokens, import_list, start, open)?;
                return Some(reference);
            }
            None
        }
        TokenKind::Ident => {
            if end >= 2 && tokens[end - 1].kind == TokenKind::Dot {
                let recv_end = end - 2;
                let member = tokens[end].text;
                if tokens[recv_end].kind == TokenKind::Ident {
                    let name = tokens[recv_end].text;
                    if let Some(path) = imports::package_path(import_list, name) {
                        if !is_locally_declared(tokens, name, recv_end) {
                            let entry = data::find(path, "", member)?;
                            return match entry.kind {
                                Kind::Var => entry.var_type.map(|reference| {
                                    TypeRefOwned::named(reference.pkg, reference.name, reference.ptr)
                                }),
                                Kind::Type | Kind::Builtin => {
                                    Some(TypeRefOwned::named(path, member, false))
                                }
                                _ => None,
                            };
                        }
                    }
                }
                let receiver = infer_expr_type(lexed, import_list, recv_end, depth + 1)?;
                if receiver.containers != 0 {
                    return None;
                }
                let entry = data::find(&receiver.pkg, &receiver.name, member)?;
                if entry.kind != Kind::Field {
                    return None;
                }
                return field_reference(entry);
            }
            match parse_ident_receiver(lexed, import_list, end, depth)? {
                Receiver::Type(reference) => Some(reference),
                Receiver::Package(_) => None,
            }
        }
        _ => None,
    }
}

fn parse_ident_receiver(
    lexed: &Lexed<'_>,
    import_list: &[Import],
    name_index: usize,
    depth: usize,
) -> Option<Receiver> {
    let tokens = &lexed.tokens;
    let name = tokens[name_index].text;
    if let Some(path) = imports::package_path(import_list, name) {
        if let Some(reference) = infer_var_type(tokens, import_list, name, name_index, depth) {
            return Some(Receiver::Type(reference));
        }
        if is_locally_declared(tokens, name, name_index) {
            return None;
        }
        return Some(Receiver::Package(path.to_string()));
    }
    if let Some(reference) = infer_var_type(tokens, import_list, name, name_index, depth) {
        return Some(Receiver::Type(reference));
    }
    if is_locally_declared(tokens, name, name_index) {
        return None;
    }
    if is_builtin_type(name) {
        return Some(Receiver::Type(TypeRefOwned::named("builtin", name, false)));
    }
    for import in import_list.iter().filter(|import| import.alias == ".") {
        if let Some(entry) = data::find(&import.path, "", name) {
            if entry.kind == Kind::Type {
                return Some(Receiver::Type(TypeRefOwned::named(&import.path, name, false)));
            }
        }
    }
    None
}

enum Decl {
    Type(TypeRefOwned),
    Unknown,
    NotDecl,
}

fn infer_var_type(
    tokens: &[Token<'_>],
    import_list: &[Import],
    name: &str,
    before: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    if depth > MAX_INFER_DEPTH {
        return None;
    }
    let func_index = enclosing_function(tokens, before);
    let body_open = func_index.and_then(|index| find_func_body(tokens, index));
    let open = open_braces(tokens, before);

    // Locals declared in the current function body and still in scope at the
    // hover: closed inner blocks are skipped.
    if let Some(body_open) = body_open {
        let scope_start = body_open + 1;
        for i in (scope_start..before).rev() {
            if tokens[i].kind != TokenKind::Ident || tokens[i].text != name {
                continue;
            }
            if !declaration_visible(tokens, i, before, &open) {
                continue;
            }
            match declaration_at(tokens, import_list, name, i, scope_start, before, depth, None) {
                Decl::Type(reference) => return Some(reference),
                Decl::Unknown => return None,
                Decl::NotDecl => {}
            }
        }
    }

    // Parameters of the current function.
    if let Some(func_index) = func_index {
        if let Some(reference) = param_type(tokens, import_list, name, func_index, depth) {
            return Some(reference);
        }
    }

    // Package-level declarations, outside every function body.
    let limit = func_index.unwrap_or(before);
    let depths = brace_depths(tokens, limit);
    for i in (0..limit).rev() {
        if depths[i] != 0 {
            continue;
        }
        if tokens[i].kind != TokenKind::Ident || tokens[i].text != name {
            continue;
        }
        if !declaration_visible(tokens, i, before, &open) {
            continue;
        }
        match declaration_at(tokens, import_list, name, i, 0, before, depth, Some(&depths)) {
            Decl::Type(reference) => return Some(reference),
            Decl::Unknown => return None,
            Decl::NotDecl => {}
        }
    }
    None
}

fn declaration_at(
    tokens: &[Token<'_>],
    import_list: &[Import],
    name: &str,
    index: usize,
    scope_start: usize,
    before: usize,
    depth: usize,
    depths: Option<&[i32]>,
) -> Decl {
    if tokens[index].kind != TokenKind::Ident || tokens[index].text != name {
        return Decl::NotDecl;
    }
    if let Some(op) = assignment_op_after(tokens, index) {
        let lhs = lhs_index(tokens, index);
        if let Some(reference) = infer_rhs(tokens, import_list, op + 1, lhs, before, depth) {
            return Decl::Type(reference);
        }
        if tokens[op].kind == TokenKind::Define {
            if is_type_switch_guard(tokens, op + 1) {
                if let Some(reference) = type_switch_case_type(tokens, import_list, index, before, op + 1, depth) {
                    return Decl::Type(reference);
                }
            }
            return Decl::Unknown;
        }
        return Decl::NotDecl;
    }
    if index >= 1
        && tokens[index - 1].kind == TokenKind::Ident
        && matches!(tokens[index - 1].text, "var" | "const")
    {
        return declaration_type(tokens, import_list, index, before, depth);
    }
    if in_var_group(tokens, index, scope_start, before, depths) {
        return declaration_type(tokens, import_list, index, before, depth);
    }
    Decl::NotDecl
}

fn declaration_type(
    tokens: &[Token<'_>],
    import_list: &[Import],
    index: usize,
    before: usize,
    depth: usize,
) -> Decl {
    let type_start = index + 1;
    if type_start < tokens.len() && tokens[type_start].kind == TokenKind::Assign {
        return infer_rhs(tokens, import_list, type_start + 1, 0, before, depth)
            .map_or(Decl::Unknown, Decl::Type);
    }
    infer_type_expr(tokens, import_list, type_start, before)
        .map_or(Decl::Unknown, |(reference, _)| Decl::Type(reference))
}

fn is_type_switch_guard(tokens: &[Token<'_>], start: usize) -> bool {
    start + 4 < tokens.len()
        && tokens[start].kind == TokenKind::Ident
        && tokens[start + 1].kind == TokenKind::Dot
        && tokens[start + 2].kind == TokenKind::LParen
        && tokens[start + 3].kind == TokenKind::Ident
        && tokens[start + 3].text == "type"
        && tokens[start + 4].kind == TokenKind::RParen
}

/// The type of the type-switch variable in the case clause containing `before`.
/// A single-type `case T:` binds the variable to T. `default`, `case nil` and
/// multi-type cases keep the switch expression's static interface type.
fn type_switch_case_type(
    tokens: &[Token<'_>],
    import_list: &[Import],
    declare_index: usize,
    before: usize,
    expr_start: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    let (body, close) = (0..declare_index).rev().find_map(|i| {
        if tokens[i].kind != TokenKind::Ident || tokens[i].text != "switch" {
            return None;
        }
        let body = find_func_body(tokens, i)?;
        if body <= declare_index {
            return None;
        }
        let close = matching_close(tokens, body, TokenKind::LBrace, TokenKind::RBrace)?;
        (before > body && before < close).then_some((body, close))
    })?;

    let switch_type = (tokens[expr_start].kind == TokenKind::Ident)
        .then(|| infer_var_type(tokens, import_list, tokens[expr_start].text, expr_start, depth + 1))
        .flatten();

    let mut clause = None;
    let mut nesting = 0i32;
    for i in body + 1..close {
        match tokens[i].kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => nesting += 1,
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => nesting -= 1,
            _ => {}
        }
        if nesting == 0 && tokens[i].kind == TokenKind::Ident && matches!(tokens[i].text, "case" | "default") {
            if let Some(start) = clause {
                if before > start && before < i {
                    return case_type(tokens, import_list, start, i, before, switch_type.as_ref());
                }
            }
            clause = Some(i);
        }
    }
    if let Some(start) = clause {
        if before > start && before < close {
            return case_type(tokens, import_list, start, close, before, switch_type.as_ref());
        }
    }
    None
}

fn case_type(
    tokens: &[Token<'_>],
    import_list: &[Import],
    start: usize,
    end: usize,
    before: usize,
    switch_type: Option<&TypeRefOwned>,
) -> Option<TypeRefOwned> {
    if tokens[start].text == "default" {
        return switch_type.cloned();
    }
    let mut nesting = 0i32;
    let mut colon = None;
    for i in start + 1..end {
        match tokens[i].kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => nesting += 1,
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => nesting -= 1,
            TokenKind::Colon if nesting == 0 => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    if before <= colon {
        return None;
    }
    let mut nesting = 0i32;
    for i in start + 1..colon {
        match tokens[i].kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => nesting += 1,
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => nesting -= 1,
            TokenKind::Comma if nesting == 0 => return switch_type.cloned(),
            _ => {}
        }
    }
    if colon == start + 2 && tokens[start + 1].kind == TokenKind::Ident && tokens[start + 1].text == "nil" {
        return switch_type.cloned();
    }
    infer_type_expr(tokens, import_list, start + 1, colon).map(|(reference, _)| reference)
}

fn enclosing_function(tokens: &[Token<'_>], before: usize) -> Option<usize> {
    for i in (0..before).rev() {
        if tokens[i].kind != TokenKind::Ident || tokens[i].text != "func" {
            continue;
        }
        let Some(body_open) = find_func_body(tokens, i) else {
            continue;
        };
        let Some(body_close) = matching_close(tokens, body_open, TokenKind::LBrace, TokenKind::RBrace) else {
            continue;
        };
        if before > body_open && before < body_close {
            return Some(i);
        }
    }
    None
}

fn open_braces(tokens: &[Token<'_>], before: usize) -> Vec<usize> {
    let mut stack = Vec::new();
    for (i, token) in tokens[..before.min(tokens.len())].iter().enumerate() {
        match token.kind {
            TokenKind::LBrace => stack.push(i),
            TokenKind::RBrace => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack
}

fn enclosing_brace(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    let mut depth = 0i32;
    for i in (0..index).rev() {
        match tokens[i].kind {
            TokenKind::RBrace => depth += 1,
            TokenKind::LBrace => {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn declaration_visible(tokens: &[Token<'_>], index: usize, before: usize, open: &[usize]) -> bool {
    if let Some(end) = control_statement_end(tokens, index) {
        if before >= end {
            return false;
        }
    }
    match enclosing_brace(tokens, index) {
        None => true,
        Some(brace) => open.contains(&brace),
    }
}

/// End of the `if`/`for`/`switch` statement whose header holds `index`, when
/// the declaration is in that header (an initializer). Such declarations are
/// scoped to the whole statement, including its branches, and end with it.
fn control_statement_end(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    let mut header = None;
    for i in (0..index).rev() {
        if tokens[i].kind != TokenKind::Ident || !matches!(tokens[i].text, "if" | "for" | "switch") {
            continue;
        }
        let body = find_func_body(tokens, i)?;
        if body > index {
            header = Some((i, body));
            break;
        }
        return None;
    }
    let (keyword, body) = header?;
    let close = matching_close(tokens, body, TokenKind::LBrace, TokenKind::RBrace)?;
    let mut end = close + 1;
    if tokens[keyword].text == "if" {
        loop {
            let is_else = tokens.get(end).map(|t| t.kind == TokenKind::Ident && t.text == "else") == Some(true);
            if !is_else {
                break;
            }
            let Some(next) = tokens.get(end + 1) else {
                break;
            };
            if next.kind == TokenKind::Ident && next.text == "if" {
                let Some(inner_body) = find_func_body(tokens, end + 1) else {
                    break;
                };
                let Some(inner_close) = matching_close(tokens, inner_body, TokenKind::LBrace, TokenKind::RBrace) else {
                    break;
                };
                end = inner_close + 1;
            } else if next.kind == TokenKind::LBrace {
                let Some(inner_close) = matching_close(tokens, end + 1, TokenKind::LBrace, TokenKind::RBrace) else {
                    break;
                };
                end = inner_close + 1;
                break;
            } else {
                break;
            }
        }
    }
    Some(end)
}

fn brace_depths(tokens: &[Token<'_>], limit: usize) -> Vec<i32> {
    let limit = limit.min(tokens.len());
    let mut depths = Vec::with_capacity(limit);
    let mut depth = 0i32;
    for token in &tokens[..limit] {
        depths.push(depth);
        match token.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace => depth -= 1,
            _ => {}
        }
    }
    depths
}

fn param_type(
    tokens: &[Token<'_>],
    import_list: &[Import],
    name: &str,
    func_index: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    let body_open = find_func_body(tokens, func_index)?;
    let mut i = func_index + 1;
    while i < body_open {
        if tokens[i].kind == TokenKind::LParen {
            let close = matching_close(tokens, i, TokenKind::LParen, TokenKind::RParen)?;
            if let Some(reference) = parse_params(tokens, import_list, i + 1, close, name, depth) {
                return Some(reference);
            }
            i = close + 1;
        } else {
            i += 1;
        }
    }
    None
}

fn parse_params(
    tokens: &[Token<'_>],
    import_list: &[Import],
    start: usize,
    end: usize,
    name: &str,
    depth: usize,
) -> Option<TypeRefOwned> {
    let mut pending: Vec<&str> = Vec::new();
    let mut segment = start;
    let mut i = start;
    while i <= end {
        let at_end = i == end;
        let comma = !at_end && tokens[i].kind == TokenKind::Comma && depth_at(tokens, start, i) == 0;
        if at_end || comma {
            if let Some(reference) = parse_param_segment(tokens, import_list, segment, i, name, &mut pending, depth) {
                return Some(reference);
            }
            segment = i + 1;
        }
        i += 1;
    }
    None
}

fn parse_param_segment<'a>(
    tokens: &[Token<'a>],
    import_list: &[Import],
    start: usize,
    end: usize,
    name: &str,
    pending: &mut Vec<&'a str>,
    depth: usize,
) -> Option<TypeRefOwned> {
    let mut j = start;
    let mut names = Vec::new();
    while j < end && tokens[j].kind == TokenKind::Ident {
        names.push(tokens[j].text);
        j += 1;
    }
    let type_start;
    if names.len() >= 2 {
        // `name pkg.Type`: the first identifier is the name, the type starts at
        // the second identifier.
        let first = names[0];
        names = vec![first];
        type_start = start + 1;
    } else if names.len() == 1 {
        if j < end && tokens[j].kind == TokenKind::Dot {
            // Unnamed qualified type, e.g. `(io.Writer)`.
            names.clear();
            type_start = start;
        } else if j < end {
            type_start = j;
        } else {
            pending.extend(names);
            return None;
        }
    } else {
        type_start = start;
    }
    let (reference, _) = infer_type_expr(tokens, import_list, type_start, end)?;
    let matches_pending = pending.iter().any(|pending_name| *pending_name == name);
    let matches_names = names.iter().any(|candidate| *candidate == name);
    pending.clear();
    if matches_pending || matches_names {
        return Some(reference);
    }
    let _ = depth;
    None
}

fn infer_rhs(
    tokens: &[Token<'_>],
    import_list: &[Import],
    start: usize,
    lhs_index: usize,
    limit: usize,
    depth: usize,
) -> Option<TypeRefOwned> {
    if start >= tokens.len() {
        return None;
    }

    if is_type_assertion(tokens, start) {
        if lhs_index != 0 {
            return None;
        }
        let close = matching_close(tokens, start + 2, TokenKind::LParen, TokenKind::RParen)?;
        if start + 3 < close && tokens[start + 3].kind == TokenKind::Ident && tokens[start + 3].text == "type" {
            return None;
        }
        let (reference, _) = infer_type_expr(tokens, import_list, start + 3, close)?;
        return Some(reference);
    }

    if is_new_call(tokens, start) {
        let close = matching_close(tokens, start + 1, TokenKind::LParen, TokenKind::RParen)?;
        let (mut reference, _) = infer_type_expr(tokens, import_list, start + 2, close)?;
        reference.ptr = true;
        return Some(reference);
    }

    if let Some(path) = package_call_path(tokens, import_list, start) {
        let function = tokens[start + 2].text;
        if is_locally_declared(tokens, tokens[start].text, start) {
            return None;
        }
        if let Some(entry) = data::find(&path, "", function) {
            return match entry.kind {
                Kind::Func | Kind::Method => entry.results.get(lhs_index).and_then(result_type),
                Kind::Type | Kind::Builtin if lhs_index == 0 => {
                    Some(TypeRefOwned::named(&path, function, false))
                }
                _ => None,
            };
        }
        return None;
    }

    if is_composite_literal(tokens, start) {
        let brace = first_top_level_brace(tokens, start)?;
        let (reference, _) = infer_type_expr(tokens, import_list, start, brace)?;
        return Some(reference);
    }

    if start + 2 < tokens.len()
        && tokens[start].kind == TokenKind::Ident
        && tokens[start + 1].kind == TokenKind::Dot
        && tokens[start + 2].kind == TokenKind::Ident
        && (start + 3 >= tokens.len() || tokens[start + 3].kind != TokenKind::LParen)
    {
        if let Some(path) = imports::package_path(import_list, tokens[start].text) {
            if is_locally_declared(tokens, tokens[start].text, start) {
                return None;
            }
            if let Some(entry) = data::find(&path, "", tokens[start + 2].text) {
                if entry.kind == Kind::Var {
                    return entry
                        .var_type
                        .map(|reference| TypeRefOwned::named(reference.pkg, reference.name, reference.ptr));
                }
            }
        }
        return None;
    }

    let start = segment_start(tokens, start, lhs_index, limit)?;
    let mut value = start;
    while value < limit && matches!(tokens[value].kind, TokenKind::Star | TokenKind::Amp) {
        value += 1;
    }
    if value < limit && tokens[value].kind == TokenKind::Ident {
        if let Some(reference) = infer_var_type(tokens, import_list, tokens[value].text, value, depth + 1) {
            return Some(reference);
        }
    }
    None
}

fn segment_start(
    tokens: &[Token<'_>],
    start: usize,
    lhs_index: usize,
    limit: usize,
) -> Option<usize> {
    let mut depth = 0i32;
    let mut segment = 0usize;
    let mut segment_start = start;
    for i in start..limit.min(tokens.len()) {
        if depth == 0
            && (tokens[i].kind == TokenKind::RBrace
                || (tokens[i].kind == TokenKind::Else && tokens[i].text == ";"))
        {
            break;
        }
        match tokens[i].kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => depth -= 1,
            TokenKind::Comma if depth == 0 => {
                if segment == lhs_index {
                    return Some(segment_start);
                }
                segment += 1;
                segment_start = i + 1;
            }
            _ => {}
        }
    }
    if segment == lhs_index {
        Some(segment_start)
    } else {
        Some(start)
    }
}

fn is_type_assertion(tokens: &[Token<'_>], start: usize) -> bool {
    start + 2 < tokens.len()
        && tokens[start].kind == TokenKind::Ident
        && tokens[start + 1].kind == TokenKind::Dot
        && tokens[start + 2].kind == TokenKind::LParen
}

fn is_new_call(tokens: &[Token<'_>], start: usize) -> bool {
    start + 1 < tokens.len()
        && tokens[start].kind == TokenKind::Ident
        && tokens[start].text == "new"
        && tokens[start + 1].kind == TokenKind::LParen
}

fn package_call_path(tokens: &[Token<'_>], import_list: &[Import], start: usize) -> Option<String> {
    if start + 3 >= tokens.len()
        || tokens[start].kind != TokenKind::Ident
        || tokens[start + 1].kind != TokenKind::Dot
        || tokens[start + 2].kind != TokenKind::Ident
        || tokens[start + 3].kind != TokenKind::LParen
    {
        return None;
    }
    imports::package_path(import_list, tokens[start].text).map(str::to_string)
}

fn is_composite_literal(tokens: &[Token<'_>], start: usize) -> bool {
    let mut i = start;
    while i < tokens.len() && matches!(tokens[i].kind, TokenKind::Star | TokenKind::Amp) {
        i += 1;
    }
    if i + 1 < tokens.len() && tokens[i].kind == TokenKind::Ident && tokens[i + 1].kind == TokenKind::LBrace {
        return true;
    }
    if i + 3 < tokens.len()
        && tokens[i].kind == TokenKind::Ident
        && tokens[i + 1].kind == TokenKind::Dot
        && tokens[i + 2].kind == TokenKind::Ident
        && tokens[i + 3].kind == TokenKind::LBrace
    {
        return true;
    }
    if i < tokens.len() && tokens[i].kind == TokenKind::LBracket {
        return first_top_level_brace(tokens, i).is_some();
    }
    i + 1 < tokens.len()
        && tokens[i].kind == TokenKind::Ident
        && tokens[i].text == "map"
        && tokens[i + 1].kind == TokenKind::LBracket
        && first_top_level_brace(tokens, i).is_some()
}

/// The first `{` outside brackets and parentheses, i.e. a composite literal's
/// body rather than a type argument or block nested in brackets.
fn first_top_level_brace(tokens: &[Token<'_>], start: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            TokenKind::LBrace => {
                if depth == 0 {
                    return Some(i);
                }
                depth += 1;
            }
            TokenKind::RBrace => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn infer_type_expr(
    tokens: &[Token<'_>],
    import_list: &[Import],
    start: usize,
    limit: usize,
) -> Option<(TypeRefOwned, usize)> {
    let mut i = start;
    let mut ptr = false;
    while i < limit {
        match tokens[i].kind {
            TokenKind::Star => {
                ptr = true;
                i += 1;
            }
            TokenKind::Amp | TokenKind::LParen => i += 1,
            _ => break,
        }
    }
    if i < limit && tokens[i].kind == TokenKind::LBracket {
        if i + 1 < limit && tokens[i + 1].kind == TokenKind::RBracket {
            let (mut element, end) = infer_type_expr(tokens, import_list, i + 2, limit)?;
            element.containers = element.containers.saturating_add(1);
            return Some((element, end));
        }
        let close = matching_close(tokens, i, TokenKind::LBracket, TokenKind::RBracket)?;
        if close >= limit {
            return None;
        }
        let (mut element, end) = infer_type_expr(tokens, import_list, close + 1, limit)?;
        element.containers = element.containers.saturating_add(1);
        return Some((element, end));
    }
    if i + 1 < limit
        && tokens[i].kind == TokenKind::Ident
        && tokens[i].text == "map"
        && tokens[i + 1].kind == TokenKind::LBracket
    {
        let key_close = matching_close(tokens, i + 1, TokenKind::LBracket, TokenKind::RBracket)?;
        if key_close >= limit {
            return None;
        }
        let (mut value, end) = infer_type_expr(tokens, import_list, key_close + 1, limit)?;
        value.containers = value.containers.saturating_add(1);
        return Some((value, end));
    }
    if i >= limit || tokens[i].kind != TokenKind::Ident {
        return None;
    }
    let first = tokens[i].text;
    if i + 2 < limit && tokens[i + 1].kind == TokenKind::Dot && tokens[i + 2].kind == TokenKind::Ident {
        let second = tokens[i + 2].text;
        let path = imports::package_path(import_list, first)?;
        let mut end = i + 3;
        if end < limit && tokens[end].kind == TokenKind::LBracket {
            end = matching_close(tokens, end, TokenKind::LBracket, TokenKind::RBracket)?;
        }
        return Some((TypeRefOwned::named(path, second, ptr), end));
    }
    if is_builtin_type(first) {
        return Some((TypeRefOwned::named("builtin", first, ptr), i + 1));
    }
    for import in import_list.iter().filter(|import| import.alias == ".") {
        if let Some(entry) = data::find(&import.path, "", first) {
            if entry.kind == Kind::Type {
                return Some((TypeRefOwned::named(&import.path, first, ptr), i + 1));
            }
        }
    }
    None
}

fn assignment_op_after(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    let mut j = index;
    loop {
        match tokens.get(j + 1)?.kind {
            TokenKind::Define | TokenKind::Assign => return Some(j + 1),
            TokenKind::Comma => {
                if tokens.get(j + 2)?.kind != TokenKind::Ident {
                    return None;
                }
                j += 2;
            }
            _ => return None,
        }
    }
}

fn is_locally_declared(tokens: &[Token<'_>], name: &str, before: usize) -> bool {
    let func_index = enclosing_function(tokens, before);
    let body_open = func_index.and_then(|index| find_func_body(tokens, index));
    let open = open_braces(tokens, before);

    if let Some(body_open) = body_open {
        let scope_start = body_open + 1;
        for i in (scope_start..before).rev() {
            if tokens[i].kind != TokenKind::Ident || tokens[i].text != name {
                continue;
            }
            if declaration_visible(tokens, i, before, &open) && is_declaration(tokens, name, i, scope_start, before, None) {
                return true;
            }
        }
    }

    if let Some(func_index) = func_index {
        if is_param_name_at(tokens, name, func_index) {
            return true;
        }
    }

    let limit = func_index.unwrap_or(before);
    let depths = brace_depths(tokens, limit);
    for i in (0..limit).rev() {
        if depths[i] != 0 {
            continue;
        }
        if tokens[i].kind != TokenKind::Ident || tokens[i].text != name {
            continue;
        }
        if declaration_visible(tokens, i, before, &open) && is_declaration(tokens, name, i, 0, before, Some(&depths)) {
            return true;
        }
    }
    false
}

fn is_declaration(
    tokens: &[Token<'_>],
    name: &str,
    index: usize,
    scope_start: usize,
    before: usize,
    depths: Option<&[i32]>,
) -> bool {
    if tokens[index].kind != TokenKind::Ident || tokens[index].text != name {
        return false;
    }
    if assignment_op_after(tokens, index).is_some() {
        return true;
    }
    if index >= 1
        && tokens[index - 1].kind == TokenKind::Ident
        && matches!(tokens[index - 1].text, "var" | "const")
    {
        return true;
    }
    in_var_group(tokens, index, scope_start, before, depths)
}

fn in_var_group(
    tokens: &[Token<'_>],
    index: usize,
    scope_start: usize,
    before: usize,
    depths: Option<&[i32]>,
) -> bool {
    for i in scope_start..index.min(tokens.len()) {
        if tokens[i].kind != TokenKind::Ident
            || !matches!(tokens[i].text, "var" | "const")
            || i + 1 >= tokens.len()
            || tokens[i + 1].kind != TokenKind::LParen
        {
            continue;
        }
        if let Some(depths) = depths {
            if depths.get(i).copied().unwrap_or(-1) != 0 {
                continue;
            }
        }
        if let Some(close) = matching_close(tokens, i + 1, TokenKind::LParen, TokenKind::RParen) {
            if index > i + 1 && index < close && close <= before {
                return true;
            }
        }
    }
    false
}

fn is_param_name_at(tokens: &[Token<'_>], name: &str, func_index: usize) -> bool {
    let Some(body_open) = find_func_body(tokens, func_index) else {
        return false;
    };
    let mut i = func_index + 1;
    while i < body_open {
        if tokens[i].kind == TokenKind::LParen {
            let Some(close) = matching_close(tokens, i, TokenKind::LParen, TokenKind::RParen) else {
                return false;
            };
            if param_names_contain(tokens, i + 1, close, name) {
                return true;
            }
            i = close + 1;
        } else {
            i += 1;
        }
    }
    false
}

fn param_names_contain(tokens: &[Token<'_>], start: usize, end: usize, name: &str) -> bool {
    let mut segment = start;
    let mut i = start;
    while i <= end {
        let at_end = i == end;
        let comma = !at_end
            && tokens[i].kind == TokenKind::Comma
            && depth_at(tokens, start, i) == 0;
        if at_end || comma {
            let mut j = segment;
            while j < i && tokens[j].kind == TokenKind::Ident {
                if tokens[j].text == name {
                    return true;
                }
                j += 1;
            }
            segment = i + 1;
        }
        i += 1;
    }
    false
}

fn find_func_body(tokens: &[Token<'_>], func_index: usize) -> Option<usize> {
    let mut i = func_index + 1;
    while i < tokens.len() {
        match tokens[i].kind {
            TokenKind::LParen => {
                i = matching_close(tokens, i, TokenKind::LParen, TokenKind::RParen)? + 1;
            }
            TokenKind::LBracket => {
                i = matching_close(tokens, i, TokenKind::LBracket, TokenKind::RBracket)? + 1;
            }
            TokenKind::LBrace => return Some(i),
            _ => i += 1,
        }
    }
    None
}

fn lhs_index(tokens: &[Token<'_>], index: usize) -> usize {
    let mut start = index;
    while start >= 2 && tokens[start - 1].kind == TokenKind::Comma && tokens[start - 2].kind == TokenKind::Ident {
        start -= 2;
    }
    tokens[start..index]
        .iter()
        .filter(|token| token.kind == TokenKind::Ident)
        .count()
}

fn depth_at(tokens: &[Token<'_>], start: usize, end: usize) -> i32 {
    let mut depth = 0i32;
    for token in &tokens[start..end] {
        match token.kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => depth -= 1,
            _ => {}
        }
    }
    depth
}

fn enclosing_open_brace(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    let mut depth = 0i32;
    for i in (0..index).rev() {
        match tokens[i].kind {
            TokenKind::RBrace => depth += 1,
            TokenKind::LBrace => {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// The start of the type expression before a composite literal's `{`, including
/// a qualifier, type arguments, and `&`/`*`.
fn type_start_before(tokens: &[Token<'_>], brace: usize) -> Option<usize> {
    let mut start = brace;
    if start > 0 && tokens[start - 1].kind == TokenKind::RBracket {
        start = matching_open(tokens, start - 1, TokenKind::LBracket, TokenKind::RBracket)?;
    }
    if start == 0 || tokens[start - 1].kind != TokenKind::Ident {
        return None;
    }
    start -= 1;
    if start >= 2 && tokens[start - 1].kind == TokenKind::Dot && tokens[start - 2].kind == TokenKind::Ident {
        start -= 2;
    }
    while start > 0 && matches!(tokens[start - 1].kind, TokenKind::Amp | TokenKind::Star) {
        start -= 1;
    }
    Some(start)
}

fn matching_open(tokens: &[Token<'_>], close: usize, open_kind: TokenKind, close_kind: TokenKind) -> Option<usize> {
    let mut depth = 0i32;
    for i in (0..=close).rev() {
        if tokens[i].kind == close_kind {
            depth += 1;
        } else if tokens[i].kind == open_kind {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn matching_close(tokens: &[Token<'_>], open: usize, open_kind: TokenKind, close_kind: TokenKind) -> Option<usize> {
    let mut depth = 0i32;
    for i in open..tokens.len() {
        if tokens[i].kind == open_kind {
            depth += 1;
        } else if tokens[i].kind == close_kind {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn result_type(reference: &data::TypeRef) -> Option<TypeRefOwned> {
    if reference.pkg.is_empty() && reference.name.is_empty() {
        return None;
    }
    Some(TypeRefOwned::named(reference.pkg, reference.name, reference.ptr))
}

fn is_builtin_type(name: &str) -> bool {
    matches!(
        name,
        "bool" | "byte" | "comparable" | "complex64" | "complex128" | "error" | "float32"
            | "float64" | "int" | "int8" | "int16" | "int32" | "int64" | "rune" | "string"
            | "uint" | "uint8" | "uint16" | "uint32" | "uint64" | "uintptr" | "any"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hover::lexer::lex;

    fn hit(source: &str, needle: &str) -> Option<&'static Entry> {
        let at = source.rfind(needle).expect(needle) + needle.len() / 2;
        let lexed = lex(source);
        let imports = imports::parse(&lexed);
        resolve(&lexed, &imports, at)
    }

    fn key(source: &str, needle: &str) -> Option<&'static str> {
        hit(source, needle).map(|entry| entry.key)
    }

    #[test]
    fn resolves_package_qualified_symbols() {
        assert_eq!(key("import \"fmt\"\nfunc f() { fmt.Println(\"x\") }", "Println"), Some("fmt||Println"));
        assert_eq!(
            key("import \"net/http\"\nvar _ = http.MethodGet", "MethodGet"),
            Some("net/http||MethodGet")
        );
    }

    #[test]
    fn resolves_package_aliases_as_qualifiers() {
        assert_eq!(key("import \"fmt\"\nfunc f() { _ = fmt.Println(\"x\") }", "fmt."), Some("fmt||"));
        assert_eq!(key("import fm \"fmt\"\nfunc f() { _ = fm.Println(\"x\") }", "fm."), Some("fmt||"));
        assert_eq!(
            key("import \"math/rand/v2\"\nvar _ = rand.Uint64", "rand."),
            Some("math/rand/v2||")
        );
        assert_eq!(
            key("import \"math/rand/v2\"\nvar _ = rand.Uint64", "Uint64"),
            Some("math/rand/v2||Uint64")
        );
    }

    #[test]
    fn package_alias_hover_respects_local_shadowing_and_declarations() {
        assert_eq!(
            key(
                "import \"fmt\"\nfunc f() { fmt := struct{ Println func() }{}; _ = fmt.Println }",
                "fmt."
            ),
            None
        );
        assert_eq!(key("import \"fmt\"\ntype S struct { fmt int }", "fmt"), None);
    }

    #[test]
    fn resolves_direct_struct_fields() {
        assert_eq!(
            key("import \"net/http\"\nfunc f(resp *http.Response) { _ = resp.StatusCode }", "StatusCode"),
            Some("net/http|Response|StatusCode")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(resp *http.Response) { _ = resp.Body }", "Body"),
            Some("net/http|Response|Body")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f() { _ = http.DefaultClient.Timeout }", "Timeout"),
            Some("net/http|Client|Timeout")
        );
        assert_eq!(
            key("import \"net/url\"\nvar u url.URL\nvar _ = u.Scheme", "Scheme"),
            Some("net/url|URL|Scheme")
        );
    }

    #[test]
    fn resolves_aliased_and_dot_imports() {
        assert_eq!(key("import f \"fmt\"\nvar _ = f.Println", "Println"), Some("fmt||Println"));
        assert_eq!(key("import . \"fmt\"\nvar _ = Println", "Println"), Some("fmt||Println"));
    }

    #[test]
    fn ambiguous_dot_imports_return_none() {
        assert_eq!(key("import (. \"fmt\"; . \"log\")\nvar _ = Println", "Println"), None);
    }

    #[test]
    fn shadowed_import_aliases_return_none() {
        let source = "import \"fmt\"\nfunc f() { fmt := struct{ Println func() }{}; fmt.Println() }";
        assert_eq!(key(source, "Println"), None);
    }

    #[test]
    fn resolves_builtins() {
        assert_eq!(key("var _ = append([]int{}, 1)", "append"), Some("builtin||append"));
    }

    #[test]
    fn unknown_qualifiers_return_none() {
        assert_eq!(key("var _ = foo.Bar", "Bar"), None);
    }

    #[test]
    fn strings_and_comments_do_not_resolve() {
        assert_eq!(key("// fmt.Println\nvar s = \"fmt.Println\"", "Println"), None);
    }

    #[test]
    fn resolves_methods_on_declared_variables() {
        assert_eq!(
            key("import \"strings\"\nfunc f() { var b strings.Builder; b.WriteString(\"x\") }", "WriteString"),
            Some("strings|Builder|WriteString")
        );
        assert_eq!(
            key("import \"strings\"\nfunc f() { b := &strings.Builder{}; b.WriteString(\"x\") }", "WriteString"),
            Some("strings|Builder|WriteString")
        );
        assert_eq!(
            key("import \"strings\"\nfunc f() { b := new(strings.Builder); b.WriteString(\"x\") }", "WriteString"),
            Some("strings|Builder|WriteString")
        );
    }

    #[test]
    fn resolves_methods_on_parameters() {
        assert_eq!(
            key("import \"net/http\"\nfunc f(c *http.Client) { c.Get(\"x\") }", "Get"),
            Some("net/http|Client|Get")
        );
    }

    #[test]
    fn resolves_package_vars_and_function_results() {
        assert_eq!(
            key("import \"net/http\"\nvar _ = http.DefaultClient.Get", "Get"),
            Some("net/http|Client|Get")
        );
        assert_eq!(
            key(
                "import (\"context\")\nfunc f() { ctx, cancel := context.WithCancel(context.Background()); defer cancel(); <-ctx.Done() }",
                "Done"
            ),
            Some("context|Context|Done")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f() { resp, err := http.Get(\"x\"); _ = resp; err.Error() }", "Error"),
            Some("builtin|error|Error")
        );
    }

    #[test]
    fn resolves_interface_vars_and_embeds() {
        assert_eq!(
            key("import \"io\"\nvar w io.Writer\nvar _ = w.Write(nil)", "Write"),
            Some("io|Writer|Write")
        );
        assert_eq!(
            key("import \"io\"\nvar rw io.ReadWriter\nvar _ = rw.Read(nil)", "Read"),
            Some("io|ReadWriter|Read")
        );
    }

    #[test]
    fn resolves_type_assertions_and_generics() {
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { v, ok := x.(*http.Client); _, _ = v, ok; v.Get(\"x\") }",
                "Get"
            ),
            Some("net/http|Client|Get")
        );
        assert_eq!(
            key("import \"sync/atomic\"\nvar p atomic.Pointer[int]\nvar _ = p.Load()", "Load"),
            Some("sync/atomic|Pointer|Load")
        );
    }

    #[test]
    fn resolves_second_result_after_a_composite_result() {
        assert_eq!(
            key(
                "import \"os\"\nfunc f() { data, err := os.ReadFile(\"x\"); _ = data; err.Error() }",
                "Error"
            ),
            Some("builtin|error|Error")
        );
    }

    #[test]
    fn resolves_second_result_before_a_later_multi_assignment() {
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f() { resp, err := http.Get(\"x\"); a, b := 1, 2; _, _ = a, b; _, _ = resp; err.Error() }",
                "Error"
            ),
            Some("builtin|error|Error")
        );
    }

    #[test]
    fn local_declarations_shadow_imports_and_builtins() {
        assert_eq!(
            key(
                "import \"fmt\"\nfunc f() { var fmt struct{ Println func() }; fmt.Println() }",
                "Println"
            ),
            None
        );
        assert_eq!(
            key("import \"fmt\"\nfunc f(fmt MyLocalType) { fmt.Println() }", "Println"),
            None
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f() { http := struct{ Client struct{ Get func() } }{}; http.Client.Get() }",
                "Get"
            ),
            None
        );
        assert_eq!(
            key("import . \"fmt\"\nfunc f() { Println := func(){}; Println() }", "Println"),
            None
        );
        assert_eq!(
            key("func f() { append := func(...int){}; append(1) }", "append"),
            None
        );
    }

    #[test]
    fn resolves_package_vars_as_values() {
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f() { c := http.DefaultClient; c.Get(\"x\") }",
                "Get"
            ),
            Some("net/http|Client|Get")
        );
        assert_eq!(
            key("import \"os\"\nfunc f() { os.Stdin.Read(nil) }", "Read"),
            Some("os|File|Read")
        );
    }

    #[test]
    fn resolves_interface_aliases_and_cross_package_embeds() {
        assert_eq!(
            key("import \"os\"\nfunc f(fi os.FileInfo) { fi.Name() }", "Name"),
            Some("os|FileInfo|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(file http.File) { file.Read(nil) }", "Read"),
            Some("net/http|File|Read")
        );
    }

    #[test]
    fn resolves_in_a_large_document() {
        let mut source = String::from("import \"os\"\nfunc f() {\n");
        for i in 0..20000 {
            source.push_str(&format!("v{i} := {i}\n"));
        }
        source.push_str("data, err := os.ReadFile(\"x\")\n_ = data\n_ = err.Error()\n}\n");
        assert_eq!(key(&source, "Error"), Some("builtin|error|Error"));
    }

    #[test]
    fn receiver_inference_stays_in_the_current_function() {
        let source = "import (\"strings\"; \"io\")\nfunc first() { r := strings.NewReader(\"x\"); _, _ = r.Read(nil) }\nfunc second(r io.Reader) { _, _ = r.Read(nil) }";
        assert_eq!(key(source, "Read"), Some("io|Reader|Read"));
    }

    #[test]
    fn receiver_inference_respects_closed_blocks() {
        let source = "import (\"strings\"; \"io\")\nfunc read(r io.Reader) {\n\tif true {\n\t\tr := strings.NewReader(\"x\")\n\t\t_, _ = r.Read(nil)\n\t}\n\t_, _ = r.Read(nil)\n}";
        assert_eq!(key(source, "Read"), Some("io|Reader|Read"));
    }

    #[test]
    fn receiver_inference_respects_if_initializers() {
        let source = "import (\"strings\"; \"io\")\nfunc read(r io.Reader) {\n\tif r := strings.NewReader(\"x\"); r != nil {\n\t\t_, _ = r.Read(nil)\n\t}\n\t_, _ = r.Read(nil)\n}";
        assert_eq!(key(source, "Read"), Some("io|Reader|Read"));
    }

    #[test]
    fn resolves_call_result_chains_and_interface_type_switches() {
        assert_eq!(
            key("import \"net/http\"\nfunc f() { http.Get(\"x\").Body.Close() }", "Close"),
            Some("io|ReadCloser|Close")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f() { http.Get(\"x\").Header.Get(\"x\") }",
                "Get"
            ),
            Some("net/http|Header|Get")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(req *http.Request) { http.DefaultClient.Do(req).Body.Close() }",
                "Close"
            ),
            Some("io|ReadCloser|Close")
        );
        assert_eq!(
            key(
                "import (\"io\"; \"bytes\"; \"strings\")\nfunc f(r io.Reader) { switch v := r.(type) { case *bytes.Buffer: _ = v; case *bytes.Buffer, *strings.Reader: v.Read(nil) } }",
                "Read"
            ),
            Some("io|Reader|Read")
        );
        assert_eq!(
            key(
                "import \"io\"\nfunc f(r io.Reader) { switch v := r.(type) { case nil: v.Read(nil) } }",
                "Read"
            ),
            Some("io|Reader|Read")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Client, *http.Server: v.Get(\"x\") } }",
                "Get"
            ),
            None
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Client: v.Get(\"x\"); default: v.Get(\"x\") } }",
                "Get"
            ),
            None
        );
    }

    #[test]
    fn resolves_default_type_switch_on_a_known_interface() {
        let source = "import \"io\"\nfunc f(r io.Reader) { switch v := r.(type) { case nil: _ = v; default: v.Read(nil) } }";
        assert_eq!(key(source, "Read"), Some("io|Reader|Read"));
    }

    #[test]
    fn resolves_chained_fields() {
        assert_eq!(
            key("import \"net/http\"\nfunc f(resp *http.Response) { _ = resp.Body.Close }", "Close"),
            Some("io|ReadCloser|Close")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(req *http.Request) { _ = req.URL.Path }", "Path"),
            Some("net/url|URL|Path")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(req *http.Request) { _ = req.URL.Scheme }", "Scheme"),
            Some("net/url|URL|Scheme")
        );
    }

    #[test]
    fn resolves_indexed_container_fields() {
        assert_eq!(
            key("import \"crypto/x509\"\nfunc f(cert *x509.Certificate) { _ = cert.Extensions[0].Id }", "Id"),
            Some("crypto/x509/pkix|Extension|Id")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(rows []http.Cookie) { _ = rows[0].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(m map[string]http.Cookie) { _ = m[\"x\"].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(rows []*http.Cookie) { _ = rows[0].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f(rows [2]http.Cookie) { _ = rows[0].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f() { rows := []http.Cookie{}; _ = rows[0].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
        assert_eq!(
            key("import \"net/http\"\nfunc f() { m := map[string]http.Cookie{}; _ = m[\"x\"].Name }", "Name"),
            Some("net/http|Cookie|Name")
        );
    }

    #[test]
    fn resolves_nested_container_fields_and_new_expressions() {
        let tls = "import \"crypto/tls\"\nfunc f(cs tls.ConnectionState) { _ = cs.VerifiedChains[0][0].Subject }";
        assert_eq!(key(tls, "Subject"), Some("crypto/x509|Certificate|Subject"));
        let slice = "import \"crypto/x509\"\nfunc f(groups [][]*x509.Certificate) { _ = groups[0][0].Subject }";
        assert_eq!(key(slice, "Subject"), Some("crypto/x509|Certificate|Subject"));
        let map = "import \"crypto/x509\"\nfunc f(m map[string][]*x509.Certificate) { _ = m[\"x\"][0].Subject }";
        assert_eq!(key(map, "Subject"), Some("crypto/x509|Certificate|Subject"));
        assert_eq!(
            key("import \"net/http\"\nfunc f() { _ = new(http.Response).StatusCode }", "StatusCode"),
            Some("net/http|Response|StatusCode")
        );
    }

    #[test]
    fn resolves_go_redis_package_alias_and_methods() {
        let source = "import \"github.com/redis/go-redis/v9\"\nfunc f(c *redis.Client) { c.Ping(ctx) }";
        let entry = hit(source, "Ping").expect("missing redis.Client.Ping");
        assert_eq!(entry.key, "github.com/redis/go-redis/v9|Client|Ping");
        assert_eq!(entry.recv, "Client");
        assert_eq!(entry.kind, Kind::Method);
        assert_eq!(key(source, "redis."), Some("github.com/redis/go-redis/v9||"));
        assert_eq!(
            key(
                "import \"github.com/redis/go-redis/v9\"\nfunc f() { _ = redis.NewClient(nil) }",
                "NewClient"
            ),
            Some("github.com/redis/go-redis/v9||NewClient")
        );
        assert_eq!(
            key(
                "import \"github.com/redis/go-redis/v9\"\nfunc f() { redis.NewClient(nil).Ping(nil) }",
                "Ping"
            ),
            Some("github.com/redis/go-redis/v9|Client|Ping")
        );
    }

    #[test]
    fn resolves_expanded_framework_symbols() {
        assert_eq!(
            key(
                "import \"github.com/spf13/cobra\"\nfunc f(cmd *cobra.Command) { _ = cmd.Execute() }",
                "Execute"
            ),
            Some("github.com/spf13/cobra|Command|Execute")
        );
        assert_eq!(
            key(
                "import \"github.com/labstack/echo/v4\"\nfunc f(c echo.Context) { _ = c.JSON(200, nil) }",
                "JSON"
            ),
            Some("github.com/labstack/echo/v4|Context|JSON")
        );
        let source = "import \"go.laravel.com\"\nfunc f() { _ = laravel.New() }";
        assert_eq!(key(source, "New"), Some("go.laravel.com||New"));
        assert_eq!(key(source, "laravel."), Some("go.laravel.com||"));
    }

    #[test]
    fn resolves_framework_symbols_and_chains() {
        assert_eq!(
            key("import \"github.com/gin-gonic/gin\"\nfunc f() { _ = gin.Default() }", "Default"),
            Some("github.com/gin-gonic/gin||Default")
        );
        assert_eq!(
            key("import \"github.com/gin-gonic/gin\"\nfunc f(r *gin.Engine) { r.GET(\"/\", nil) }", "GET"),
            Some("github.com/gin-gonic/gin|Engine|GET")
        );
        assert_eq!(
            key("import \"github.com/gin-gonic/gin\"\nfunc f() { gin.Default().GET(\"/\", nil) }", "GET"),
            Some("github.com/gin-gonic/gin|Engine|GET")
        );
        assert_eq!(
            key("import \"github.com/gin-gonic/gin\"\nfunc f() { gin.Default().Group(\"/v1\").GET(\"/\", nil) }", "GET"),
            Some("github.com/gin-gonic/gin|RouterGroup|GET")
        );
        assert_eq!(
            key("import \"github.com/gin-gonic/gin\"\nfunc f(c *gin.Context) { c.JSON(200, nil) }", "JSON"),
            Some("github.com/gin-gonic/gin|Context|JSON")
        );
        assert_eq!(
            key("import \"gorm.io/gorm\"\nfunc f() { db, _ := gorm.Open(nil, nil); db.Create(nil) }", "Create"),
            Some("gorm.io/gorm|DB|Create")
        );
        assert_eq!(
            key("import \"gorm.io/gorm\"\nfunc f(db *gorm.DB) { db.Where(\"x\").First(nil) }", "First"),
            Some("gorm.io/gorm|DB|First")
        );
        assert_eq!(
            key(
                "import \"gorm.io/gorm\"\nfunc f() { db, _ := gorm.Open(nil, nil); db.Where(\"x\").First(nil) }",
                "First"
            ),
            Some("gorm.io/gorm|DB|First")
        );
    }

    #[test]
    fn resolves_composite_literal_field_names() {
        assert_eq!(
            key("import \"net/http\"\nvar _ = http.Response{StatusCode: 200}", "StatusCode"),
            Some("net/http|Response|StatusCode")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nvar _ = http.Response{StatusCode: 200, Status: \"OK\"}",
                "Status:"
            ),
            Some("net/http|Response|Status")
        );
        assert_eq!(
            key("import \"net/http\"\nvar _ = http.Request{Header: http.Header{}, Method: \"GET\"}", "Method"),
            Some("net/http|Request|Method")
        );
        assert_eq!(key("type S struct { append int }\nvar _ = S{append: 1}", "append"), None);
    }

    #[test]
    fn resolves_promoted_embedded_fields_and_methods() {
        assert_eq!(
            key("import \"archive/zip\"\nfunc f(file *zip.File) { _ = file.Name }", "Name"),
            Some("archive/zip|File|Name")
        );
        assert_eq!(
            key("import \"archive/zip\"\nfunc f(file *zip.File) { _ = file.ModTime }", "ModTime"),
            Some("archive/zip|File|ModTime")
        );
    }

    #[test]
    fn resolves_type_switch_cases() {
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Client: v.Get(\"x\") } }",
                "Get"
            ),
            Some("net/http|Client|Get")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Server: v.ListenAndServe() } }",
                "ListenAndServe"
            ),
            Some("net/http|Server|ListenAndServe")
        );
        assert_eq!(
            key(
                "import \"net/http\"\nfunc f(x any) { switch v := x.(type) { case *http.Client: if true { v.Get(\"x\") } } }",
                "Get"
            ),
            Some("net/http|Client|Get")
        );
    }
}
