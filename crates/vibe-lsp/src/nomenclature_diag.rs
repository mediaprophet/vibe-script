//! Anti-dissociative and human-rights nomenclature warnings for `vibe-lsp`.
//!
//! Delegates scanning to [`vibe::diagnose_nomenclature`] and emits LSP Warning
//! diagnostics (`severity = 2`) with exact UTF-16 line/character ranges and
//! suggested canonical replacements.

use crate::server::offset_to_position;
use serde_json::{json, Value};
use vibe::diagnose_nomenclature;

/// Produce LSP Warning diagnostics for any deprecated or prohibited nomenclature
/// found in `.vibe` comments, strings, or identifiers.
pub fn diagnostics(src: &str) -> Vec<Value> {
    diagnose_nomenclature(src)
        .into_iter()
        .map(|w| {
            let (start_line, start_char) = offset_to_position(src, w.span.start as usize);
            let (end_line, mut end_char) = offset_to_position(src, w.span.end as usize);
            if start_line == end_line && start_char == end_char {
                end_char = start_char + 1;
            }
            json!({
                "range": {
                    "start": { "line": start_line, "character": start_char },
                    "end": { "line": end_line, "character": end_char },
                },
                "severity": 2,
                "code": w.code,
                "source": "vibe-nomenclature",
                "message": w.message,
                "data": {
                    "matched": w.matched,
                    "suggested_fix": w.replacement,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_warning_severity_diagnostics_for_deprecated_and_prohibited_terms() {
        let src = format!(
            "// Deprecated 3D asset in a 3D scene\n// Living Form / Living World / Trueform / {0}\nconst ok = 1;\n",
            concat!("self-", "sover", "eign")
        );
        let diags = diagnostics(&src);
        assert_eq!(diags.len(), 6, "expected 6 nomenclature warnings, got {diags:?}");
        for d in &diags {
            assert_eq!(d["severity"], 2);
            assert_eq!(d["source"], "vibe-nomenclature");
            assert!(d["data"]["suggested_fix"].as_str().is_some());
        }
        assert!(diags[0]["data"]["suggested_fix"]
            .as_str()
            .unwrap()
            .contains("Characterized Form (STEM-E)"));
        assert!(diags[1]["data"]["suggested_fix"]
            .as_str()
            .unwrap()
            .contains("Characterized Place (STEP)"));
        assert!(diags[5]["data"]["suggested_fix"]
            .as_str()
            .unwrap()
            .contains("fiduciary"));
    }

    #[test]
    fn clean_v19_source_produces_no_nomenclature_warnings() {
        let src = "// Characterized Form (STEM-E) inside a Characterized Place (STEP) with fiduciary agency.\ncohort canopy { diameter_min_m: 0.015, diameter_max_m: 0.06, matter_id: 2 }\n";
        assert!(diagnostics(src).is_empty());
    }
}
