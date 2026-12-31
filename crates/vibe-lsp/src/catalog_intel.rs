//! Workshop-dialect completion and hover from the Vibe catalog.

use serde_json::{json, Value};

#[path = "catalog_intel_symbols.rs"]
mod catalog_intel_symbols;
#[path = "render_fx_intel.rs"]
mod render_fx_intel;

use catalog_intel_symbols::{
    clinic_chunk, extension_provider_completions, extension_provider_hover, stage6_hover_at,
    stdlib_v2_all_bindings, vocab_hover, KEYWORDS, PUPPETEER_SYMBOLS,
};
use vibe::catalog::{
    canonical_id, describe, families, family_of, methods_for_family, ALL_INVOKE_IDS,
};
use vibe::extension_registry::ExtensionRegistry;

pub fn completions_at(src: &str, line: usize, character: usize) -> Vec<Value> {
    let offset = position_to_offset(src, line, character);
    let prefix = &src[..offset.min(src.len())];
    if let Some(pfx) = prefix_before_colon(prefix) {
        let chunk = clinic_chunk();
        if chunk.prefixes.contains_key(pfx) {
            let base = chunk.prefix_iri(pfx).unwrap_or("");
            return chunk
                .terms
                .iter()
                .filter_map(|t| t.iri.strip_prefix(base).map(|local| (t, local)))
                .map(|(t, local)| {
                    json!({
                        "label": local,
                        "kind": 12,
                        "detail": t.label.clone().unwrap_or_else(|| t.iri.clone()),
                        "documentation": format!("`{}:{}`\n{}", pfx, local, t.iri),
                        "insertText": local,
                    })
                })
                .collect();
        }
    }
    if let Some(family) = family_before_dot(prefix) {
        let methods = methods_for_family(family);
        if !methods.is_empty() {
            return methods
                .into_iter()
                .map(|id| {
                    let method = id.rsplit('.').next().unwrap_or(id);
                    json!({
                        "label": method,
                        "kind": 3,
                        "detail": describe(id),
                        "insertText": method,
                        "documentation": format!("`using {family};` leases this invoke"),
                    })
                })
                .collect();
        }
        let ns_prefix = format!("{family}.");
        let stdlib_matches: Vec<Value> = stdlib_v2_all_bindings()
            .filter_map(|id| id.strip_prefix(&ns_prefix).map(|m| (id, m)))
            .map(|(id, method)| {
                json!({
                    "label": method,
                    "kind": 3,
                    "detail": format!("VibeScript v0.02 stdlib `{id}`"),
                    "insertText": method,
                    "documentation": format!("Built-in pure v0.02 stdlib function `{id}(...)`"),
                })
            })
            .collect();
        if !stdlib_matches.is_empty() {
            return stdlib_matches;
        }
        let ext_matches = extension_provider_completions(family);
        if !ext_matches.is_empty() {
            return ext_matches;
        }
        let fx_matches = render_fx_intel::render_fx_dot_completions(family);
        if !fx_matches.is_empty() {
            return fx_matches;
        }
    }
    static DEFAULT_COMPLETIONS: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DEFAULT_COMPLETIONS
        .get_or_init(|| {
            let mut out = Vec::new();
            for (label, detail) in KEYWORDS {
                out.push(json!({
                    "label": label,
                    "kind": 14,
                    "detail": detail,
                }));
            }
            for (label, kind, detail, docs) in PUPPETEER_SYMBOLS {
                out.push(json!({
                    "label": label,
                    "kind": kind,
                    "detail": detail,
                    "documentation": docs,
                    "insertText": label,
                }));
            }
            for fam in families() {
                out.push(json!({
                    "label": fam,
                    "kind": 9,
                    "detail": format!("Catalog family — `using {fam};` then `{fam}.method(...)`"),
                    "insertText": fam,
                }));
            }
            let reg = ExtensionRegistry::with_builtin_providers();
            for p in reg.iter_providers() {
                let d = p.descriptor();
                out.push(json!({
                    "label": d.short_alias,
                    "kind": 9,
                    "detail": format!("ABI extension provider `{}` (`{}`)", d.short_alias, d.canonical_iri.iri),
                    "insertText": d.short_alias,
                }));
            }
            for id in ALL_INVOKE_IDS.iter().copied().take(32) {
                out.push(json!({
                    "label": id,
                    "kind": 3,
                    "detail": describe(id),
                }));
            }
            out.extend(render_fx_intel::render_fx_completions());
            out
        })
        .clone()
}

pub fn hover_at(src: &str, line: usize, character: usize) -> String {
    let offset = position_to_offset(src, line, character);
    if let Some(stage_hover) = stage6_hover_at(src, offset) {
        return stage_hover;
    }
    let token = ident_path_at(src, offset);
    if token.is_empty() {
        return "**VibeScript** (`vibe-0.1`)\n\nWorkshop dialect: `using Family;` then `Family.method(...)`. Modal verbs stay terms unless the engine family is leased.".into();
    }
    let clean_token = token.trim_end_matches(':');
    for (sym, _, detail, docs) in PUPPETEER_SYMBOLS {
        if *sym == token || *sym == clean_token {
            return format!("**`{sym}`**\n\n{detail}\n\n{docs}");
        }
    }
    if let Some(id) = canonical_id(&token) {
        let lease = family_of(id)
            .map(|f| format!("\n\nLease: `using {f};`"))
            .unwrap_or_default();
        return format!(
            "**`{id}`**\n\n{}\n\nType: host invoke (fail-closed).{lease}",
            describe(&token)
        );
    }
    if let Some(hover) = vocab_hover(&token) {
        return hover;
    }
    if stdlib_v2_all_bindings().any(|id| id == token) {
        return format!(
            "**`{token}`**\n\nVibeScript v0.02 built-in standard library / CBOR-LD / web-runtime binding (pure, deterministic, zero-heap hot-path safe)."
        );
    }
    if let Some(ext_hover) = extension_provider_hover(&token) {
        return ext_hover;
    }
    if let Some(fx_hover) = render_fx_intel::render_fx_hover(&token) {
        return fx_hover;
    }
    for (kw, detail) in KEYWORDS {
        if *kw == token || *kw == clean_token {
            return format!("**`{kw}`**\n\n{detail}");
        }
    }
    format!("**`{token}`**\n\n{}", describe(&token))
}

pub fn workspace_edit_for_fix(uri: &str, diagnostic: &Value, src: &str) -> Option<Value> {
    let fix = diagnostic
        .pointer("/data/suggested_fix")
        .and_then(|v| v.as_str())?;
    let range = diagnostic.get("range").cloned().unwrap_or_else(|| {
        json!({
            "start": { "line": 0, "character": 0 },
            "end": { "line": 0, "character": 0 }
        })
    });
    let insert = if fix.starts_with("add `using") || fix.contains("using Family") {
        let fam = family_from_source_diagnostic(src).unwrap_or("Animation");
        format!("using {fam};\n")
    } else if fix.starts_with("add requires") {
        format!("{fix}\n")
    } else {
        format!("/* {fix} */\n")
    };
    let insert_range = if insert.starts_with("using ")
        || insert.starts_with("add requires")
        || insert.starts_with("requires")
    {
        json!({ "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } })
    } else {
        range
    };
    Some(json!({
        "changes": {
            uri: [{
                "range": insert_range,
                "newText": insert,
            }]
        }
    }))
}

fn family_from_source_diagnostic(src: &str) -> Option<&'static str> {
    families().into_iter().find(|&fam| src.contains(fam))
}

fn prefix_before_colon(prefix: &str) -> Option<&str> {
    let trimmed = prefix.trim_end();
    let trimmed = trimmed.strip_suffix(':')?;
    let start = trimmed
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|i| i + 1)
        .unwrap_or(0);
    let pfx = &trimmed[start..];
    if pfx.is_empty() {
        return None;
    }
    Some(pfx)
}

fn family_before_dot(prefix: &str) -> Option<&str> {
    let trimmed = prefix.trim_end();
    let trimmed = trimmed.strip_suffix('.')?;
    let start = trimmed
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .map(|i| i + 1)
        .unwrap_or(0);
    let fam = &trimmed[start..];
    if fam.is_empty() {
        return None;
    }
    Some(fam)
}

fn ident_path_at(src: &str, offset: usize) -> String {
    let bytes = src.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    let mut i = offset.min(bytes.len().saturating_sub(1));
    while i > 0 {
        let c = bytes[i] as char;
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == ':' {
            break;
        }
        i = i.saturating_sub(1);
    }
    let mut start = i;
    while start > 0 {
        let c = bytes[start - 1] as char;
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == ':' {
            start -= 1;
        } else {
            break;
        }
    }
    let mut end = i;
    while end < bytes.len() {
        let c = bytes[end] as char;
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == ':' {
            end += 1;
        } else {
            break;
        }
    }
    src[start..end].to_string()
}

pub fn position_to_offset(src: &str, line: usize, character: usize) -> usize {
    let mut cur_line = 0;
    let mut cur_char = 0;
    for (i, ch) in src.char_indices() {
        if cur_line == line && cur_char >= character {
            return i;
        }
        if ch == '\n' {
            cur_line += 1;
            cur_char = 0;
            if cur_line > line {
                return i;
            }
        } else {
            cur_char += ch.len_utf16();
        }
    }
    src.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_dot_completes_methods() {
        let items = completions_at("using Render;\nRender.", 1, 7);
        let labels: Vec<String> = items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        assert!(
            labels
                .iter()
                .any(|l| l.contains("gpu_init") || l == "gpu_init"),
            "expected Render.gpu_* methods, got {labels:?}"
        );
        assert!(!labels.iter().any(|l| l == "cell"));
    }

    #[test]
    fn hover_catalog_path() {
        let src = "using Animation;\nAnimation.orbit_spin(t)";
        let text = hover_at(src, 1, 12);
        assert!(text.contains("orbit_spin") || text.contains("evaluate_preset"));
        assert!(text.contains("using"));
    }

    #[test]
    fn hover_snomed_term_shows_iri_and_label() {
        let src =
            "prefix snomed: <http://snomed.info/id/>;\npure fn f() { return snomed:386661006; }\n";
        let text = hover_at(src, 1, 32);
        assert!(text.contains("386661006"), "{text}");
        assert!(text.contains("http://snomed.info/id/"), "{text}");
        assert!(text.contains("Fever") || text.contains("IRI"), "{text}");
    }

    #[test]
    fn snomed_colon_completes_locals() {
        let items = completions_at("prefix snomed: <http://snomed.info/id/>;\nsnomed:", 1, 7);
        let labels: Vec<String> = items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        assert!(
            labels.iter().any(|l| l == "386661006"),
            "expected SNOMED locals, got {labels:?}"
        );
    }

    #[test]
    fn stdlib_v2_and_cbor_ld_dot_completes_and_hovers() {
        let dec_items = completions_at("decimal.", 0, 8);
        let dec_labels: Vec<String> = dec_items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        assert!(
            dec_labels.iter().any(|l| l == "from_str") && dec_labels.iter().any(|l| l == "add"),
            "expected decimal.* methods, got {dec_labels:?}"
        );

        let cbor_items = completions_at("cbor_ld.", 0, 8);
        let cbor_labels: Vec<String> = cbor_items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        assert!(
            cbor_labels.iter().any(|l| l == "ingest_json")
                && cbor_labels.iter().any(|l| l == "encode"),
            "expected cbor_ld.* methods, got {cbor_labels:?}"
        );

        let hover = hover_at("cbor_ld.ingest_json(raw, origin)", 0, 10);
        assert!(hover.contains("cbor_ld.ingest_json") && hover.contains("v0.02"), "{hover}");

        let ext_items = completions_at("mech.kinematics.", 0, 16);
        let ext_labels: Vec<String> = ext_items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        assert!(
            ext_labels.iter().any(|l| l == "verlet_step")
                && ext_labels.iter().any(|l| l == "kinetic_energy"),
            "expected mech.kinematics.* ABI functions, got {ext_labels:?}"
        );

        let ext_hover = hover_at("mech.kinematics.verlet_step(pos, vel, acc, dt)", 0, 20);
        assert!(
            ext_hover.contains("https://qualiadb.org/ext/etalon/mechanics")
                && ext_hover.contains("Contract SHA-256"),
            "{ext_hover}"
        );
    }

    #[test]
    fn puppeteer_completions_and_hover_docs() {
        let items = completions_at("", 0, 0);
        let labels: Vec<String> = items
            .iter()
            .filter_map(|v| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            .collect();
        for expected in [
            "direction",
            "aura",
            "pulse",
            "cohort",
            "wind_field",
            "InstructiveDirectionEnvelope",
            "StructuralCohortSelector",
            "CorrelatedWindField",
            "diameter_min_m",
            "diameter_max_m",
            "matter_id",
            "cohort_id",
            "cohort_envelope_actuate",
            "STAGE-6:ACTUATE",
        ] {
            assert!(
                labels.iter().any(|l| l == expected),
                "expected completion '{expected}' in {labels:?}"
            );
        }

        assert!(hover_at("direction aura breeze {}", 0, 2).contains("InstructiveDirectionEnvelope"));
        assert!(hover_at("direction aura breeze {}", 0, 11).contains("DirectionMode::Aura"));
        assert!(hover_at("direction pulse gust {}", 0, 11).contains("DirectionMode::Pulse"));
        assert!(hover_at("cohort branches {}", 0, 2).contains("CohortDescriptor"));
        assert!(hover_at("wind_field valley {}", 0, 4).contains("FluidPressureField"));
        assert!(hover_at("InstructiveDirectionEnvelope", 0, 5).contains("64 B"));
        assert!(hover_at("StructuralCohortSelector", 0, 5).contains("32 B"));
        assert!(hover_at("CorrelatedWindField", 0, 5).contains("48 B"));
        assert!(hover_at("diameter_min_m: 0.015", 0, 4).contains("metres"));
        assert!(hover_at("diameter_max_m: 0.060", 0, 4).contains("diameter_min_m"));
        assert!(hover_at("matter_id: 7", 0, 3).contains("Matter64Record"));
        assert!(hover_at("cohort_id: 3", 0, 3).contains("0xFFFF_FFFF"));
        assert!(hover_at("// STAGE-6:ACTUATE cohort actuation", 0, 6).contains("cohort_envelope_actuate"));
    }
}
