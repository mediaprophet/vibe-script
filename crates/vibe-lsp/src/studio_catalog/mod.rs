// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0.
//! Embedded Hypermedia Studio (1,300 morphisms) and Synth-Audit (102 `audit.*` capabilities)
//! completion and hover catalog for `vibe-lsp`.

mod audit_caps;
mod batch_01;
mod batch_02;
mod batch_03;
mod batch_04;
mod batch_05;

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use vibe::catalog::{describe, ALL_INVOKE_IDS};

pub use audit_caps::AUDIT_CAPABILITIES;

/// Compact compile-time descriptor for a Hypermedia Studio asset-production morphism.
#[derive(Debug, Clone, Copy)]
pub struct StudioMorphismEntry {
    pub id: &'static str,
    pub aliases: &'static [&'static str],
    pub category: &'static str,
    pub owner: &'static str,
    pub summary: &'static str,
    pub domain: &'static str,
    pub codomain: &'static str,
    pub arguments: &'static str,
}

pub const STUDIO_MORPHISM_COUNT: usize = batch_01::BATCH.len()
    + batch_02::BATCH.len()
    + batch_03::BATCH.len()
    + batch_04::BATCH.len()
    + batch_05::BATCH.len();

const ALL_STUDIO_MORPHISMS: [StudioMorphismEntry; STUDIO_MORPHISM_COUNT] = {
    let mut out = [batch_01::BATCH[0]; STUDIO_MORPHISM_COUNT];
    let batches: [&[StudioMorphismEntry]; 5] = [
        batch_01::BATCH,
        batch_02::BATCH,
        batch_03::BATCH,
        batch_04::BATCH,
        batch_05::BATCH,
    ];
    let mut out_idx = 0usize;
    let mut b = 0usize;
    while b < batches.len() {
        let slice = batches[b];
        let mut i = 0usize;
        while i < slice.len() {
            out[out_idx] = slice[i];
            out_idx += 1;
            i += 1;
        }
        b += 1;
    }
    assert!(out_idx == STUDIO_MORPHISM_COUNT);
    out
};

/// Complete embedded 1,300-morphism Hypermedia Studio catalog.
pub static STUDIO_MORPHISMS: &[StudioMorphismEntry] = &ALL_STUDIO_MORPHISMS;

fn studio_index() -> &'static HashMap<&'static str, &'static StudioMorphismEntry> {
    static INDEX: OnceLock<HashMap<&'static str, &'static StudioMorphismEntry>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(STUDIO_MORPHISMS.len() * 3);
        for m in STUDIO_MORPHISMS {
            map.entry(m.id).or_insert(m);
            for &alias in m.aliases {
                map.entry(alias).or_insert(m);
            }
        }
        map
    })
}

fn audit_index() -> &'static HashMap<&'static str, &'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(AUDIT_CAPABILITIES.len());
        for &(id, summary) in AUDIT_CAPABILITIES {
            map.insert(id, summary);
        }
        map
    })
}

pub fn lookup_studio_morphism(id_or_alias: &str) -> Option<&'static StudioMorphismEntry> {
    studio_index().get(id_or_alias).copied()
}

pub fn lookup_audit_capability(id: &str) -> Option<(&'static str, &'static str)> {
    audit_index().get_key_value(id).map(|(&k, &v)| (k, v))
}

pub fn format_studio_morphism_hover(entry: &StudioMorphismEntry, queried: &str) -> String {
    let alias_note = if queried != entry.id {
        format!("\n- **Resolved Alias:** `{queried}` -> `{}`", entry.id)
    } else if !entry.aliases.is_empty() {
        format!("\n- **Aliases:** `{}`", entry.aliases.join("`, `"))
    } else {
        String::new()
    };
    format!(
        "**`{}`** _(Hypermedia Studio Morphism — category `{}`)_\n\n{}\n\n- **Domain:** `{}`\n- **Codomain:** `{}`\n- **Arguments:** `{}`\n- **Owner:** `{}`{}\n- **Invocation:** `capability.invoke(\"{}\", {{ ... }})`\n- **Requires:** `requires [capability(\"capability.invoke\"), capability(\"{}\")];`",
        entry.id,
        entry.category,
        entry.summary,
        entry.domain,
        entry.codomain,
        entry.arguments,
        entry.owner,
        alias_note,
        entry.id,
        entry.id,
    )
}

pub fn format_audit_capability_hover(id: &str, summary: &str) -> String {
    format!(
        "**`{id}`** _(Synth-Audit VibeScript Host Capability)_\n\n{summary}\n\n- **Invocation:** `capability.invoke(\"{id}\", {{ ... }})`\n- **Requires:** `requires [capability(\"capability.invoke\"), capability(\"{id}\")];`"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapabilityStringKind {
    Invoke,
    Requires,
}

#[derive(Debug, Clone, Copy)]
struct CapabilityStringCtx<'a> {
    kind: CapabilityStringKind,
    typed_prefix: &'a str,
    content_start: usize,
    content_end: usize,
}

/// Comment-aware scanner that returns the string literal content when `offset` lies inside
/// or on the quotes of a double-quoted string literal (`"..."`).
pub fn quoted_string_at(src: &str, offset: usize) -> Option<&str> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    while i < n {
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        if bytes[i] == b'"' {
            let quote_open = i;
            i += 1;
            let mut quote_close = None;
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                    continue;
                }
                if bytes[i] == b'"' {
                    quote_close = Some(i);
                    i += 1;
                    break;
                }
                if bytes[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            let end_content = quote_close.unwrap_or(i);
            let end_inclusive = quote_close.unwrap_or(i);
            if offset >= quote_open && offset <= end_inclusive {
                return Some(&src[quote_open + 1..end_content]);
            }
            continue;
        }
        i += 1;
    }
    None
}

fn detect_capability_string_ctx(src: &str, offset: usize) -> Option<CapabilityStringCtx<'_>> {
    let clamped = offset.min(src.len());
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut active_quote_open: Option<usize> = None;

    while i < clamped {
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        if bytes[i] == b'"' {
            let open = i;
            i += 1;
            let mut closed_before_cursor = false;
            while i < clamped {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' || bytes[i] == b'\n' {
                    closed_before_cursor = true;
                    i += 1;
                    break;
                }
                i += 1;
            }
            if !closed_before_cursor {
                active_quote_open = Some(open);
                break;
            }
            continue;
        }
        i += 1;
    }

    let quote_open = active_quote_open?;
    let content_start = quote_open + 1;
    if clamped < content_start {
        return None;
    }

    // Find end of current string content (up to closing quote or newline/EOF).
    let mut end_scan = clamped;
    while end_scan < n {
        if bytes[end_scan] == b'\\' {
            end_scan = (end_scan + 2).min(n);
            continue;
        }
        if bytes[end_scan] == b'"' || bytes[end_scan] == b'\n' || bytes[end_scan] == b'\r' {
            break;
        }
        end_scan += 1;
    }

    // Inspect tokens immediately preceding `quote_open`: expect `(` after `capability.invoke` or `capability`.
    let before_quote = src[..quote_open].trim_end();
    let before_paren = before_quote.strip_suffix('(')?.trim_end();

    let kind = if let Some(before_invoke) = before_paren.strip_suffix("invoke") {
        let prev_ok = before_invoke
            .chars()
            .next_back()
            .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(true);
        if !prev_ok {
            return None;
        }
        let before_dot = before_invoke.trim_end().strip_suffix('.')?.trim_end();
        let before_cap = before_dot.strip_suffix("capability")?;
        let cap_boundary_ok = before_cap
            .chars()
            .next_back()
            .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(true);
        if !cap_boundary_ok {
            return None;
        }
        CapabilityStringKind::Invoke
    } else if let Some(before_cap) = before_paren.strip_suffix("capability") {
        let cap_boundary_ok = before_cap
            .chars()
            .next_back()
            .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(true);
        if !cap_boundary_ok {
            return None;
        }
        CapabilityStringKind::Requires
    } else {
        return None;
    };

    Some(CapabilityStringCtx {
        kind,
        typed_prefix: &src[content_start..clamped],
        content_start,
        content_end: end_scan,
    })
}

fn byte_offset_to_lsp_pos(src: &str, byte_offset: usize) -> (usize, usize) {
    let clamped = byte_offset.min(src.len());
    let mut line = 0usize;
    let mut line_start = 0usize;
    for (idx, b) in src[..clamped].bytes().enumerate() {
        if b == b'\n' {
            line += 1;
            line_start = idx + 1;
        }
    }
    let character: usize = src[line_start..clamped].chars().map(char::len_utf16).sum();
    (line, character)
}

/// Provide 1,300 Hypermedia Studio + 102 `audit.*` + Poet host capability completions
/// when the cursor is inside `capability.invoke("..."` or `requires [capability("..."`.
pub fn capability_string_completions(src: &str, offset: usize) -> Option<Vec<Value>> {
    let ctx = detect_capability_string_ctx(src, offset)?;
    let (start_line, start_char) = byte_offset_to_lsp_pos(src, ctx.content_start);
    let (end_line, end_char) = byte_offset_to_lsp_pos(src, ctx.content_end);
    let edit_range = json!({
        "start": { "line": start_line, "character": start_char },
        "end": { "line": end_line, "character": end_char }
    });

    let pfx = ctx.typed_prefix;
    let mut seen = HashSet::with_capacity(STUDIO_MORPHISMS.len() + AUDIT_CAPABILITIES.len() + 256);
    let mut out = Vec::new();

    let matches_prefix = |id: &str, aliases: &[&str]| -> bool {
        pfx.is_empty() || id.starts_with(pfx) || aliases.iter().any(|a| a.starts_with(pfx))
    };

    if ctx.kind == CapabilityStringKind::Requires && matches_prefix("capability.invoke", &[]) {
        seen.insert("capability.invoke");
        out.push(json!({
            "label": "capability.invoke",
            "kind": 3,
            "detail": "Master capability gate authorizing `capability.invoke(\"<id>\", args)` calls (`E300`)",
            "documentation": "Required alongside each target capability identifier in `requires [capability(\"capability.invoke\"), capability(\"...\")];`.",
            "insertText": "capability.invoke",
            "filterText": "capability.invoke",
            "textEdit": { "range": edit_range, "newText": "capability.invoke" },
        }));
    }

    for m in STUDIO_MORPHISMS {
        if matches_prefix(m.id, m.aliases) && seen.insert(m.id) {
            out.push(json!({
                "label": m.id,
                "kind": 3,
                "detail": format!("[studio:{}] {}", m.category, m.summary),
                "documentation": format!(
                    "Domain: `{}` -> Codomain: `{}`\nArguments: `{}`\nOwner: `{}`",
                    m.domain, m.codomain, m.arguments, m.owner
                ),
                "insertText": m.id,
                "filterText": m.id,
                "textEdit": { "range": edit_range, "newText": m.id },
            }));
        }
    }

    for &(id, summary) in AUDIT_CAPABILITIES {
        if matches_prefix(id, &[]) && seen.insert(id) {
            out.push(json!({
                "label": id,
                "kind": 3,
                "detail": format!("[synth-audit] {summary}"),
                "documentation": format_audit_capability_hover(id, summary),
                "insertText": id,
                "filterText": id,
                "textEdit": { "range": edit_range, "newText": id },
            }));
        }
    }

    for &id in ALL_INVOKE_IDS {
        if matches_prefix(id, &[]) && seen.insert(id) {
            out.push(json!({
                "label": id,
                "kind": 3,
                "detail": describe(id),
                "insertText": id,
                "filterText": id,
                "textEdit": { "range": edit_range, "newText": id },
            }));
        }
    }

    Some(out)
}
