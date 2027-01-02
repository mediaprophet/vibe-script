// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0.
//! LSP `textDocument/documentSymbol` and `textDocument/definition` navigation over `vibe::Program`.

use crate::catalog_intel::position_to_offset;
use crate::server::offset_to_position;
use serde_json::{json, Value};
use vibe::{
    ArmBody, Block, EffectClass, Item, Program, Span, Stmt,
};

fn span_to_lsp_range(src: &str, span: Span) -> Value {
    let (start_line, start_char) = offset_to_position(src, span.start as usize);
    let (end_line, mut end_char) = offset_to_position(src, span.end as usize);
    if start_line == end_line && end_char < start_char {
        end_char = start_char;
    }
    json!({
        "start": { "line": start_line, "character": start_char },
        "end": { "line": end_line, "character": end_char },
    })
}

/// Locate the identifier `name` inside `outer` span so `DocumentSymbol.selectionRange`
/// is exact and strictly contained within `DocumentSymbol.range`.
fn find_ident_span_within(src: &str, outer: Span, name: &str) -> Span {
    let start = (outer.start as usize).min(src.len());
    let end = (outer.end as usize).min(src.len()).max(start);
    if name.is_empty() || start >= end {
        return outer;
    }
    let slice = &src[start..end];
    let mut search_from = 0usize;
    while let Some(rel) = slice[search_from..].find(name) {
        let idx = search_from + rel;
        let after = idx + name.len();
        let prev_ok = idx == 0
            || !slice[..idx]
                .chars()
                .next_back()
                .map(|c| c.is_alphanumeric() || c == '_')
                .unwrap_or(false);
        let next_ok = after >= slice.len()
            || !slice[after..]
                .chars()
                .next()
                .map(|c| c.is_alphanumeric() || c == '_')
                .unwrap_or(false);
        if prev_ok && next_ok {
            let abs_start = (start + idx) as u32;
            let abs_end = (start + after) as u32;
            return Span::new(abs_start, abs_end);
        }
        search_from = after;
    }
    outer
}

fn effect_label(effect: Option<EffectClass>, is_async: bool) -> &'static str {
    match (effect, is_async) {
        (Some(EffectClass::External), true) => "effect async fn",
        (Some(EffectClass::External), false) => "effect fn",
        (Some(EffectClass::Pure), _) => "pure fn",
        (Some(EffectClass::Hot), _) => "hot fn",
        (Some(EffectClass::Cold), _) => "cold fn",
        (Some(EffectClass::Async), _) | (None, true) => "async fn",
        (None, false) => "fn",
    }
}

fn make_doc_symbol(
    src: &str,
    name: &str,
    detail: &str,
    kind: u8,
    outer_span: Span,
    children: Option<Vec<Value>>,
) -> Value {
    let sel_span = find_ident_span_within(src, outer_span, name);
    let mut sym = json!({
        "name": name,
        "detail": detail,
        "kind": kind,
        "range": span_to_lsp_range(src, outer_span),
        "selectionRange": span_to_lsp_range(src, sel_span),
    });
    if let Some(ch) = children {
        if !ch.is_empty() {
            sym["children"] = Value::Array(ch);
        }
    }
    sym
}

/// Emit hierarchical LSP `DocumentSymbol` items from `vibe::parse_program`.
///
/// Covers `Function` (12), `Hook` (24), `Enum` (10) + variants (22), `Cell` (7),
/// `Const` (14), `Field` (8), `Material` (23), and `Law` (11), plus Puppeteer/Present items.
pub fn document_symbols(src: &str) -> Vec<Value> {
    let Ok(program) = vibe::parse_program(src) else {
        return Vec::new();
    };
    let mut symbols = Vec::new();

    for item in &program.items {
        match item {
            Item::Function(f) => {
                let detail = format!(
                    "{} ({} params)",
                    effect_label(f.effect, f.is_async),
                    f.params.len()
                );
                symbols.push(make_doc_symbol(src, &f.name, &detail, 12, f.span, None));
            }
            Item::Hook(h) => {
                let hook_name = h.path.join(":");
                let first_seg = h.path.first().map(String::as_str).unwrap_or(&hook_name);
                let sel = find_ident_span_within(src, h.span, first_seg);
                symbols.push(json!({
                    "name": hook_name,
                    "detail": format!("on event hook ({} params)", h.params.len()),
                    "kind": 24,
                    "range": span_to_lsp_range(src, h.span),
                    "selectionRange": span_to_lsp_range(src, sel),
                }));
            }
            Item::Enum(e) => {
                let children: Vec<Value> = e
                    .variants
                    .iter()
                    .map(|v| make_doc_symbol(src, &v.name, "variant", 22, v.span, None))
                    .collect();
                symbols.push(make_doc_symbol(
                    src,
                    &e.name,
                    "enum",
                    10,
                    e.span,
                    Some(children),
                ));
            }
            Item::Cell(c) => {
                symbols.push(make_doc_symbol(src, &c.name, "cell", 7, c.span, None));
            }
            Item::Const(c) => {
                let detail = c
                    .ty
                    .as_ref()
                    .map(|t| format!("const: {}", t.name))
                    .unwrap_or_else(|| "const".to_string());
                symbols.push(make_doc_symbol(src, &c.name, &detail, 14, c.span, None));
            }
            Item::Field(f) => {
                let detail = format!("field: {}", f.ty.name);
                symbols.push(make_doc_symbol(src, &f.name, &detail, 8, f.span, None));
            }
            Item::Material(m) => {
                symbols.push(make_doc_symbol(src, &m.name, "material", 23, m.span, None));
            }
            Item::Law(l) => {
                symbols.push(make_doc_symbol(src, &l.name, "law", 11, l.span, None));
            }
            Item::Present(p) => {
                symbols.push(make_doc_symbol(src, &p.name, "present", 5, p.span, None));
            }
            Item::Direction(d) => {
                symbols.push(make_doc_symbol(src, &d.name, "direction", 23, d.span, None));
            }
            Item::Cohort(c) => {
                symbols.push(make_doc_symbol(src, &c.name, "cohort", 23, c.span, None));
            }
            Item::WindField(w) => {
                symbols.push(make_doc_symbol(src, &w.name, "wind_field", 23, w.span, None));
            }
            Item::Bind(_) | Item::Statement(_) => {}
        }
    }

    symbols
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

/// Extract `(optional_qualifier_before_dot, ident_under_cursor)` at UTF-8 byte `offset`.
fn ident_with_qualifier_at(src: &str, offset: usize) -> Option<(Option<String>, String)> {
    if src.is_empty() {
        return None;
    }
    let mut probe = offset.min(src.len());
    // Ensure UTF-8 char boundary.
    while probe > 0 && !src.is_char_boundary(probe) {
        probe -= 1;
    }
    let char_at_probe = src[probe..].chars().next();
    if !char_at_probe.map(is_ident_char).unwrap_or(false) {
        // Step back one char if cursor is right at the end of an identifier.
        if let Some((prev_idx, prev_ch)) = src[..probe].char_indices().next_back() {
            if is_ident_char(prev_ch) {
                probe = prev_idx;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }

    let mut start = probe;
    while let Some((prev_idx, prev_ch)) = src[..start].char_indices().next_back() {
        if is_ident_char(prev_ch) {
            start = prev_idx;
        } else {
            break;
        }
    }

    let mut end = probe;
    for (rel, ch) in src[probe..].char_indices() {
        if is_ident_char(ch) {
            end = probe + rel + ch.len_utf8();
        } else {
            break;
        }
    }

    let ident = src[start..end].to_string();
    if ident.is_empty() || ident.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        return None;
    }

    // Check for immediately preceding `Qualifier.`
    let before = src[..start].trim_end_matches([' ', '\t']);
    let qualifier = if let Some(before_dot) = before.strip_suffix('.') {
        let before_dot = before_dot.trim_end_matches([' ', '\t']);
        let mut q_start = before_dot.len();
        while let Some((prev_idx, prev_ch)) = before_dot[..q_start].char_indices().next_back() {
            if is_ident_char(prev_ch) {
                q_start = prev_idx;
            } else {
                break;
            }
        }
        let q = &before_dot[q_start..];
        if !q.is_empty() && !q.chars().next().unwrap().is_ascii_digit() {
            Some(q.to_string())
        } else {
            None
        }
    } else {
        None
    };

    Some((qualifier, ident))
}

fn find_local_in_block(block: &Block, ident: &str, cursor_offset: u32) -> Option<Span> {
    if cursor_offset < block.span.start || cursor_offset > block.span.end {
        return None;
    }
    let mut best: Option<Span> = None;
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { span, name, .. } => {
                if name == ident && span.start <= cursor_offset {
                    best = Some(*span);
                }
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                if let Some(s) = find_local_in_block(then_block, ident, cursor_offset) {
                    return Some(s);
                }
                if let Some(eb) = else_block {
                    if let Stmt::Block(b) = eb.as_ref() {
                        if let Some(s) = find_local_in_block(b, ident, cursor_offset) {
                            return Some(s);
                        }
                    }
                }
            }
            Stmt::For {
                span, name, body, ..
            } => {
                if cursor_offset >= body.span.start && cursor_offset <= body.span.end {
                    if let Some(s) = find_local_in_block(body, ident, cursor_offset) {
                        return Some(s);
                    }
                    if name == ident {
                        return Some(*span);
                    }
                }
            }
            Stmt::While { body, .. } | Stmt::Transaction { body, .. } => {
                if let Some(s) = find_local_in_block(body, ident, cursor_offset) {
                    return Some(s);
                }
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    if let ArmBody::Block(b) = &arm.body {
                        if let Some(s) = find_local_in_block(b, ident, cursor_offset) {
                            return Some(s);
                        }
                    }
                }
            }
            Stmt::Block(b) => {
                if let Some(s) = find_local_in_block(b, ident, cursor_offset) {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    best
}

fn find_declaration_span(
    program: &Program,
    qualifier: Option<&str>,
    ident: &str,
    cursor_offset: u32,
) -> Option<Span> {
    // 1. Enum.Variant qualified reference
    if let Some(q) = qualifier {
        for item in &program.items {
            if let Item::Enum(e) = item {
                if e.name == q {
                    for v in &e.variants {
                        if v.name == ident {
                            return Some(v.span);
                        }
                    }
                }
            }
        }
        return None;
    }

    // 2. Local let / parameter inside enclosing function or hook
    for item in &program.items {
        match item {
            Item::Function(f)
                if cursor_offset >= f.span.start && cursor_offset <= f.span.end =>
            {
                if let Some(s) = find_local_in_block(&f.body, ident, cursor_offset) {
                    return Some(s);
                }
                for p in &f.params {
                    if p.name == ident {
                        return Some(p.span);
                    }
                }
            }
            Item::Hook(h) if cursor_offset >= h.span.start && cursor_offset <= h.span.end => {
                if let Some(s) = find_local_in_block(&h.body, ident, cursor_offset) {
                    return Some(s);
                }
                for p in &h.params {
                    if p.name == ident {
                        return Some(p.span);
                    }
                }
            }
            _ => {}
        }
    }

    // 3. Top-level declarations: Function, Enum, Cell, Const, Field, Material, Law, Present, Puppeteer
    for item in &program.items {
        match item {
            Item::Function(f) if f.name == ident => return Some(f.span),
            Item::Enum(e) if e.name == ident => return Some(e.span),
            Item::Cell(c) if c.name == ident => return Some(c.span),
            Item::Const(c) if c.name == ident => return Some(c.span),
            Item::Field(f) if f.name == ident => return Some(f.span),
            Item::Material(m) if m.name == ident => return Some(m.span),
            Item::Law(l) if l.name == ident => return Some(l.span),
            Item::Present(p) if p.name == ident => return Some(p.span),
            Item::Direction(d) if d.name == ident => return Some(d.span),
            Item::Cohort(c) if c.name == ident => return Some(c.span),
            Item::WindField(w) if w.name == ident => return Some(w.span),
            Item::Statement(Stmt::Let { span, name, .. }) if name == ident => return Some(*span),
            _ => {}
        }
    }

    None
}

/// Resolve `textDocument/definition` to an LSP `Location` (`{ uri, range }`) or `null`.
pub fn goto_definition(uri: &str, src: &str, line: usize, character: usize) -> Value {
    let offset = position_to_offset(src, line, character);
    let Some((qualifier, ident)) = ident_with_qualifier_at(src, offset) else {
        return Value::Null;
    };
    let Ok(program) = vibe::parse_program(src) else {
        return Value::Null;
    };
    let Some(decl_span) =
        find_declaration_span(&program, qualifier.as_deref(), &ident, offset as u32)
    else {
        return Value::Null;
    };
    json!({
        "uri": uri,
        "range": span_to_lsp_range(src, decl_span),
    })
}
