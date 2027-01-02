use crate::catalog_intel::{completions_at, hover_at};
use crate::server::{encode_message, read_message, LspServer};
use crate::studio_catalog::{AUDIT_CAPABILITIES, STUDIO_MORPHISMS};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{BufReader, Cursor};

#[test]
fn discovery_request_returns_actual_manifest_without_executable_claims() {
    let input = encode_message(r#"{"jsonrpc":"2.0","id":9,"method":"vibe/extensionManifest"}"#);
    let mut output = Vec::new();
    LspServer::new(BufReader::new(Cursor::new(input)), &mut output)
        .run()
        .unwrap();
    let response = read_message(&mut BufReader::new(Cursor::new(output)))
        .unwrap()
        .unwrap();
    let v: Value = serde_json::from_str(&response).unwrap();
    assert_eq!(v["id"], 9);
    assert_eq!(v["result"], vibe_tooling::reference_preview().unwrap());
    assert_eq!(v["result"]["manifest"]["authorization"], "not_assessed");

    let input_cat = encode_message(r#"{"jsonrpc":"2.0","id":10,"method":"vibe/extensionCatalog"}"#);
    let mut output_cat = Vec::new();
    LspServer::new(BufReader::new(Cursor::new(input_cat)), &mut output_cat)
        .run()
        .unwrap();
    let response_cat = read_message(&mut BufReader::new(Cursor::new(output_cat)))
        .unwrap()
        .unwrap();
    let v_cat: Value = serde_json::from_str(&response_cat).unwrap();
    assert_eq!(v_cat["id"], 10);
    assert_eq!(
        v_cat["result"],
        vibe_tooling::export_all_builtin_providers().unwrap()
    );
    assert_eq!(v_cat["result"]["catalog"]["provider_count"], 11);
    assert!(v_cat["result"]["catalog"]["qudt_units"]
        .as_array()
        .unwrap()
        .len()
        >= 14);
}

#[test]
fn studio_1300_and_audit_102_capability_invoke_and_requires_completions_and_hovers() {
    assert_eq!(STUDIO_MORPHISMS.len(), 1300);
    assert_eq!(AUDIT_CAPABILITIES.len(), 102);

    // 1. Inside `capability.invoke("` -> 1,300/1,300 Studio + 102/102 Audit completions
    let invoke_src = r#"effect fn build() { let h = capability.invoke(""#;
    let invoke_items = completions_at(invoke_src, 0, invoke_src.len());
    let invoke_labels: HashSet<&str> = invoke_items
        .iter()
        .filter_map(|v| v.get("label").and_then(Value::as_str))
        .collect();
    for m in STUDIO_MORPHISMS {
        assert!(
            invoke_labels.contains(m.id),
            "missing Studio morphism completion '{}'",
            m.id
        );
    }
    for &(audit_id, _) in AUDIT_CAPABILITIES {
        assert!(
            invoke_labels.contains(audit_id),
            "missing audit capability completion '{audit_id}'"
        );
    }

    // 2. Inside `requires [capability("` -> includes `capability.invoke` + all 1,300 + 102
    let req_src = r#"requires [capability(""#;
    let req_items = completions_at(req_src, 0, req_src.len());
    let req_labels: HashSet<&str> = req_items
        .iter()
        .filter_map(|v| v.get("label").and_then(Value::as_str))
        .collect();
    assert!(req_labels.contains("capability.invoke"));
    assert!(req_labels.contains("hypermedia.locus.construct"));
    assert!(req_labels.contains("audit.browser.launch"));

    // 3. Prefix-filtered completion inside `capability.invoke("audit.visual.`
    let filt_src = r#"capability.invoke("audit.visual.""#;
    let filt_items = completions_at(filt_src, 0, filt_src.len() - 1);
    let filt_labels: Vec<&str> = filt_items
        .iter()
        .filter_map(|v| v.get("label").and_then(Value::as_str))
        .collect();
    assert!(filt_labels.contains(&"audit.visual.check_flash_safety"));
    assert!(!filt_labels.contains(&"hypermedia.locus.construct"));

    // 4. Markdown hovers on quoted capability ID strings (Studio canonical, Studio alias, and Audit)
    let hover_studio = hover_at(
        r#"let x = capability.invoke("hypermedia.manifold.extrude", {});"#,
        0,
        34,
    );
    assert!(hover_studio.contains("hypermedia.manifold.extrude"));
    assert!(hover_studio.contains("Hypermedia Studio Morphism"));
    assert!(hover_studio.contains("**Domain:**"));
    assert!(hover_studio.contains("**Codomain:**"));

    let hover_alias = hover_at(
        r#"let x = capability.invoke("synth.profile.create", {});"#,
        0,
        32,
    );
    assert!(hover_alias.contains("hypermedia.locus.construct"));
    assert!(hover_alias.contains("Resolved Alias"));

    let hover_audit = hover_at(
        r#"requires [capability("audit.visual.check_flash_safety")];"#,
        0,
        30,
    );
    assert!(hover_audit.contains("audit.visual.check_flash_safety"));
    assert!(hover_audit.contains("Harding"));
}

#[test]
fn stdlib_v2_missing_34_bindings_and_uncapped_top_level_completions() {
    for (ns_src, col, expected_method) in [
        ("ui.", 3, "solve"),
        ("ui.", 3, "stylesheet"),
        ("vec.", 4, "to_svg"),
        ("type.", 5, "resolve_stack"),
        ("surface.", 8, "viewport_10d"),
        ("scene3d.", 8, "backend_profile"),
        ("morphism.", 9, "pipeline_spec"),
        ("yaml_ld.", 8, "envelope"),
    ] {
        let items = completions_at(ns_src, 0, col);
        let labels: Vec<&str> = items
            .iter()
            .filter_map(|v| v.get("label").and_then(Value::as_str))
            .collect();
        assert!(
            labels.contains(&expected_method),
            "expected `{expected_method}` in `{ns_src}` completions, got {labels:?}"
        );
    }

    let hover_pipe = hover_at("morphism.pipeline_spec(stages)", 0, 12);
    assert!(hover_pipe.contains("morphism.pipeline_spec") && hover_pipe.contains("v0.02"));

    // Top-level completions include ALL_INVOKE_IDS without the old `.take(32)` cap
    let top_items = completions_at("", 0, 0);
    let top_labels: HashSet<&str> = top_items
        .iter()
        .filter_map(|v| v.get("label").and_then(Value::as_str))
        .collect();
    for &invoke_id in vibe::catalog::ALL_INVOKE_IDS {
        assert!(
            top_labels.contains(invoke_id),
            "ALL_INVOKE_IDS entry '{invoke_id}' missing from top-level completions"
        );
    }
    assert!(top_labels.contains("morphism"));
    assert!(top_labels.contains("scene3d"));
}

#[test]
fn lsp_did_close_did_save_document_symbol_and_definition_roundtrip() {
    let uri = "file:///nav.vibe";
    let src = "\
const LIMIT: i64 = 100;
enum Mode { Fast, Safe }
field pressure_ambient: f64 unit: <qudt:KiloPascal>;
material oak: Material density: 720.0;
cell score := LIMIT;
law safety_cap when score > LIMIT => LIMIT;
pure fn compute(x: i64) -> i64 {
  return x + score + LIMIT;
}
on tick(dt: f64) {
  let m = Mode.Fast;
  let y = compute(LIMIT);
}
";

    let init = encode_message(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    let open = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": { "uri": uri, "languageId": "vibe", "version": 1, "text": src }
            }
        }))
        .unwrap(),
    );
    let doc_sym = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/documentSymbol",
            "params": { "textDocument": { "uri": uri } }
        }))
        .unwrap(),
    );
    // Definition queries:
    // Line 7: `  return x + score + LIMIT;` -> `score` at char 14 (decl line 4), `LIMIT` at char 22 (decl line 0)
    // Line 10: `  let m = Mode.Fast;` -> `Mode` at char 11 (decl line 1)
    // Line 11: `  let y = compute(LIMIT);` -> `compute` at char 12 (decl line 6)
    let def_cell = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 7, "character": 14 } }
        }))
        .unwrap(),
    );
    let def_const = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 7, "character": 22 } }
        }))
        .unwrap(),
    );
    let def_enum = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 10, "character": 11 } }
        }))
        .unwrap(),
    );
    let def_fn = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 11, "character": 12 } }
        }))
        .unwrap(),
    );
    let did_save = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": { "textDocument": { "uri": uri } }
        }))
        .unwrap(),
    );
    let did_close = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": { "textDocument": { "uri": uri } }
        }))
        .unwrap(),
    );
    // After didClose, documentSymbol on the closed URI must return empty array (URI removed from map)
    let doc_sym_after_close = encode_message(
        &serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "textDocument/documentSymbol",
            "params": { "textDocument": { "uri": uri } }
        }))
        .unwrap(),
    );

    let stream = format!(
        "{init}{open}{doc_sym}{def_cell}{def_const}{def_enum}{def_fn}{did_save}{did_close}{doc_sym_after_close}"
    );
    let mut out = Vec::new();
    LspServer::new(BufReader::new(Cursor::new(stream)), &mut out)
        .run()
        .unwrap();

    let mut reader = BufReader::new(Cursor::new(out));
    let mut by_id = std::collections::HashMap::new();
    let mut diag_notifications = Vec::new();
    while let Some(raw) = read_message(&mut reader).unwrap() {
        let msg: Value = serde_json::from_str(&raw).unwrap();
        if let Some(id) = msg.get("id").and_then(Value::as_i64) {
            by_id.insert(id, msg);
        } else if msg.get("method").and_then(Value::as_str)
            == Some("textDocument/publishDiagnostics")
        {
            diag_notifications.push(msg);
        }
    }

    assert_eq!(
        by_id[&1]["result"]["capabilities"]["documentSymbolProvider"],
        true
    );
    assert_eq!(
        by_id[&1]["result"]["capabilities"]["definitionProvider"],
        true
    );

    let syms = by_id[&2]["result"].as_array().unwrap();
    let sym_names: Vec<&str> = syms
        .iter()
        .filter_map(|s| s.get("name").and_then(Value::as_str))
        .collect();
    for expected in [
        "LIMIT",
        "Mode",
        "pressure_ambient",
        "oak",
        "score",
        "safety_cap",
        "compute",
        "tick",
    ] {
        assert!(
            sym_names.contains(&expected),
            "missing DocumentSymbol '{expected}' in {sym_names:?}"
        );
    }

    assert_eq!(by_id[&3]["result"]["range"]["start"]["line"], 4); // cell score
    assert_eq!(by_id[&4]["result"]["range"]["start"]["line"], 0); // const LIMIT
    assert_eq!(by_id[&5]["result"]["range"]["start"]["line"], 1); // enum Mode
    assert_eq!(by_id[&6]["result"]["range"]["start"]["line"], 6); // pure fn compute

    // didOpen + didSave + didClose each published diagnostics; didClose cleared them and dropped doc
    assert_eq!(diag_notifications.len(), 3);
    assert_eq!(
        diag_notifications.last().unwrap()["params"]["diagnostics"],
        json!([])
    );
    assert_eq!(by_id[&7]["result"], json!([]));
}
