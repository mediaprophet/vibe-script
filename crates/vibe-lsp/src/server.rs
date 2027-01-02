//! LSP server implementation — JSON-RPC over stdin/stdout (P1.3).

use crate::catalog_intel::{completions_at, hover_at, workspace_edit_for_fix};
use crate::navigation::{document_symbols, goto_definition};
use crate::nomenclature_diag::diagnostics as nomenclature_diagnostics;
use crate::target_capabilities::{diagnostics as target_diagnostics, TargetProfile};
use crate::wesl_intel;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use vibe::projectional::{project_program, ProjectOptions};
use vibe::{diagnose, parse_program, Diagnostic};

/// LSP message framing: Content-Length header + blank line + JSON body.
pub fn encode_message(json: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{}", json.len(), json)
}

/// Read one LSP message from the reader. Returns None on EOF.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<String>> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();

    // Read headers until blank line.
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None); // EOF
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break; // End of headers
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length: ") {
            content_length = rest.parse::<usize>().ok();
        }
    }

    let len = match content_length {
        Some(l) => l,
        None => return Ok(None),
    };

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    Ok(Some(String::from_utf8_lossy(&body).to_string()))
}

/// Precomputed line-start byte offsets for `O(log L)` byte-offset to LSP position lookup.
struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    fn new(src: &str) -> Self {
        let mut line_starts = vec![0];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self { line_starts }
    }

    fn position(&self, src: &str, offset: usize) -> (usize, usize) {
        let clamped = offset.min(src.len());
        let line = self.line_starts.partition_point(|&start| start <= clamped).saturating_sub(1);
        let line_start = self.line_starts[line];
        let character: usize = src[line_start..clamped]
            .chars()
            .map(char::len_utf16)
            .sum();
        (line, character)
    }

    fn offset_for_position(&self, src: &str, line: usize, character_utf16: usize) -> usize {
        if line >= self.line_starts.len() {
            return src.len();
        }
        let start = self.line_starts[line];
        let end = self
            .line_starts
            .get(line + 1)
            .copied()
            .unwrap_or(src.len());
        let mut utf16 = 0usize;
        for (rel, ch) in src[start..end].char_indices() {
            if utf16 >= character_utf16 || ch == '\n' || ch == '\r' {
                return start + rel;
            }
            utf16 += ch.len_utf16();
        }
        end
    }
}

fn apply_incremental_change(doc: &mut String, change: &Value) {
    let Some(text) = change.get("text").and_then(Value::as_str) else {
        return;
    };
    let Some(range) = change.get("range") else {
        doc.clear();
        doc.push_str(text);
        return;
    };
    let start_line = range
        .pointer("/start/line")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let start_char = range
        .pointer("/start/character")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let end_line = range
        .pointer("/end/line")
        .and_then(Value::as_u64)
        .unwrap_or(start_line as u64) as usize;
    let end_char = range
        .pointer("/end/character")
        .and_then(Value::as_u64)
        .unwrap_or(start_char as u64) as usize;

    let idx = LineIndex::new(doc);
    let start = idx.offset_for_position(doc, start_line, start_char);
    let end = idx.offset_for_position(doc, end_line, end_char).max(start);
    doc.replace_range(start..end, text);
}

/// Convert a byte offset to an LSP (0-based line, 0-based character) position.
pub fn offset_to_position(src: &str, offset: usize) -> (usize, usize) {
    LineIndex::new(src).position(src, offset)
}

fn diagnostic_to_lsp_indexed(diag: &Diagnostic, src: &str, idx: &LineIndex) -> Value {
    let (start_line, start_char) = idx.position(src, diag.span.start as usize);
    let (end_line, mut end_char) = idx.position(src, diag.span.end as usize);
    if start_line == end_line && start_char == end_char {
        end_char = start_char + 1;
    }

    let mut map = serde_json::Map::new();
    map.insert(
        "range".to_string(),
        json!({
            "start": { "line": start_line, "character": start_char },
            "end": { "line": end_line, "character": end_char }
        }),
    );
    map.insert("severity".to_string(), json!(severity_for_code(&diag.code)));
    map.insert("code".to_string(), json!(format!("{:?}", diag.code)));
    map.insert("message".to_string(), json!(diag.message));
    if let Some(fix) = &diag.suggested_fix {
        map.insert("data".to_string(), json!({ "suggested_fix": fix }));
    }

    Value::Object(map)
}

/// Map a DiagCode to an LSP severity (1=Error, 2=Warning, 3=Info, 4=Hint).
fn severity_for_code(code: &vibe::DiagCode) -> u8 {
    match code {
        vibe::DiagCode::E001 => 1, // parse error
        vibe::DiagCode::E100 => 1, // unknown binding / type error
        vibe::DiagCode::E200 => 1, // effect mismatch
        vibe::DiagCode::E300 => 1, // missing capability
        vibe::DiagCode::E400 => 1, // budget / unbounded loop
        vibe::DiagCode::E500 => 1, // policy violation
        vibe::DiagCode::E600 => 1, // runtime error
        vibe::DiagCode::E700 => 1, // deontic phase violation
        vibe::DiagCode::E701 => 1, // mut violation
        vibe::DiagCode::E702 => 2, // capability held / not yet on this target — warning
        vibe::DiagCode::E800 => 1, // disclosure denied
    }
}

/// Get diagnostics for a VibeScript source string (up to eight, matching diagnose).
#[cfg(test)]
pub fn get_diagnostics(src: &str) -> Vec<Value> {
    get_diagnostics_for_target(src, TargetProfile::NativeHybrid)
}

/// Combine language diagnostics with the selected execution-target contract.
pub fn get_diagnostics_for_target(src: &str, target: TargetProfile) -> Vec<Value> {
    let report = diagnose(src);
    let mut diagnostics = Vec::new();
    let idx = LineIndex::new(src);
    if report.valid {
        diagnostics.extend(target_diagnostics(src, target));
        diagnostics.extend(nomenclature_diagnostics(src));
        diagnostics.extend(wesl_intel::wesl_diagnostics(src, false));
        return diagnostics;
    } else if report.errors.is_empty() {
        if let Some(err) = report.error {
            diagnostics.push(diagnostic_to_lsp_indexed(&err, src, &idx));
        }
    } else {
        diagnostics.extend(
            report
                .errors
                .iter()
                .map(|d| diagnostic_to_lsp_indexed(d, src, &idx)),
        );
    }
    diagnostics.extend(target_diagnostics(src, target));
    diagnostics.extend(nomenclature_diagnostics(src));
    diagnostics.extend(wesl_intel::wesl_diagnostics(src, false));
    diagnostics
}

fn get_diagnostics_for_uri(uri: &str, src: &str, target: TargetProfile) -> Vec<Value> {
    if wesl_intel::is_wesl_uri(uri) {
        wesl_intel::wesl_diagnostics(src, true)
    } else {
        get_diagnostics_for_target(src, target)
    }
}

/// The LSP server state.
pub struct LspServer<R: BufRead, W: Write> {
    reader: R,
    writer: W,
    documents: HashMap<String, String>,
    target: TargetProfile,
    shutdown: bool,
}

impl<R: BufRead, W: Write> LspServer<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader,
            writer,
            documents: HashMap::new(),
            target: TargetProfile::default(),
            shutdown: false,
        }
    }

    /// Run the server loop.
    pub fn run(&mut self) -> io::Result<()> {
        loop {
            let msg = match read_message(&mut self.reader)? {
                Some(m) => m,
                None => return Ok(()), // EOF
            };
            let request: Value = match serde_json::from_str(&msg) {
                Ok(v) => v,
                Err(_) => continue,
            };
            self.handle_message(request)?;
            if self.shutdown {
                return Ok(());
            }
        }
    }

    fn send_response(&mut self, response: Value) -> io::Result<()> {
        let json = serde_json::to_string(&response)?;
        let framed = encode_message(&json);
        self.writer.write_all(framed.as_bytes())?;
        self.writer.flush()
    }

    fn send_notification(&mut self, method: &str, params: Value) -> io::Result<()> {
        let notification = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        self.send_response(notification)
    }

    fn handle_message(&mut self, msg: Value) -> io::Result<()> {
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = msg.get("id").cloned();

        match method {
            "initialize" => {
                self.target = TargetProfile::parse(
                    msg.pointer("/params/initializationOptions/vibeTarget")
                        .and_then(|value| value.as_str())
                        .or_else(|| {
                            msg.pointer("/params/initializationOptions/vibe/target")
                                .and_then(|value| value.as_str())
                        }),
                );
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "capabilities": {
                            "experimental": {
                                "vibeExtensionManifest": true,
                                "vibeExtensionCatalog": true,
                            },
                            "textDocumentSync": 2, // incremental sync
                            "diagnosticProvider": true,
                            "completionProvider": {
                                "triggerCharacters": [".", ":", "\"", "(", "{", "@"]
                            },
                            "hoverProvider": true,
                            "codeActionProvider": true,
                            "documentFormattingProvider": true,
                            "documentSymbolProvider": true,
                            "definitionProvider": true,
                        },
                        "serverInfo": {
                            "name": "vibe-lsp",
                            "version": "0.0.1",
                        }
                    }
                });
                self.send_response(response)?;
            }
            "vibe/extensionManifest" => {
                self.send_response(json!({"jsonrpc": "2.0", "id": id,
                    "result": vibe_tooling::reference_preview().unwrap_or_else(|e| json!({"error": format!("{e:?}")}))}))?;
            }
            "vibe/extensionCatalog" => {
                self.send_response(json!({"jsonrpc": "2.0", "id": id,
                    "result": vibe_tooling::export_all_builtin_providers().unwrap_or_else(|e| json!({"error": format!("{e:?}")}))}))?;
            }
            "initialized" => {
                // No response needed for notification.
            }
            "workspace/didChangeConfiguration" => {
                self.target = TargetProfile::parse(
                    msg.pointer("/params/settings/vibe/target")
                        .and_then(|value| value.as_str())
                        .or_else(|| {
                            msg.pointer("/params/settings/vibeTarget")
                                .and_then(|value| value.as_str())
                        }),
                );
                let uris: Vec<String> = self.documents.keys().cloned().collect();
                for uri in uris {
                    self.publish_diagnostics(&uri)?;
                }
            }
            "shutdown" => {
                self.shutdown = true;
                let response = json!({ "jsonrpc": "2.0", "id": id, "result": null });
                self.send_response(response)?;
            }
            "exit" => {
                return Ok(());
            }
            "textDocument/didOpen" => {
                if let Some(params) = msg.get("params") {
                    if let Some(uri) = params.pointer("/textDocument/uri").and_then(|v| v.as_str())
                    {
                        let text = params
                            .pointer("/textDocument/text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        self.documents.insert(uri.to_string(), text.to_string());
                        self.publish_diagnostics(uri)?;
                    }
                }
            }
            "textDocument/didChange" => {
                if let Some(params) = msg.get("params") {
                    if let Some(uri) = params.pointer("/textDocument/uri").and_then(|v| v.as_str())
                    {
                        if let Some(changes) =
                            params.pointer("/contentChanges").and_then(|v| v.as_array())
                        {
                            let doc = self.documents.entry(uri.to_string()).or_default();
                            for change in changes {
                                apply_incremental_change(doc, change);
                            }
                        }
                        self.publish_diagnostics(uri)?;
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = msg
                    .pointer("/params/textDocument/uri")
                    .and_then(|v| v.as_str())
                {
                    self.documents.remove(uri);
                    self.send_notification(
                        "textDocument/publishDiagnostics",
                        json!({
                            "uri": uri,
                            "diagnostics": [],
                        }),
                    )?;
                }
            }
            "textDocument/didSave" => {
                if let Some(params) = msg.get("params") {
                    if let Some(uri) = params.pointer("/textDocument/uri").and_then(|v| v.as_str())
                    {
                        if let Some(text) = params.get("text").and_then(|v| v.as_str()) {
                            self.documents.insert(uri.to_string(), text.to_string());
                        }
                        if self.documents.contains_key(uri) {
                            self.publish_diagnostics(uri)?;
                        }
                    }
                }
            }
            "textDocument/documentSymbol" => {
                let uri = msg
                    .pointer("/params/textDocument/uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let symbols = if wesl_intel::is_wesl_uri(uri) {
                    Vec::new()
                } else {
                    let src = self.documents.get(uri).map(String::as_str).unwrap_or("");
                    document_symbols(src)
                };
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": symbols,
                });
                self.send_response(response)?;
            }
            "textDocument/definition" => {
                let (uri, src, line, character) = self.completion_context(msg.get("params"));
                let location = if wesl_intel::is_wesl_uri(uri) {
                    Value::Null
                } else {
                    goto_definition(uri, src, line, character)
                };
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": location,
                });
                self.send_response(response)?;
            }
            "textDocument/completion" => {
                let (uri, src, line, character) = self.completion_context(msg.get("params"));
                let completions = if wesl_intel::is_wesl_uri(uri) {
                    wesl_intel::wesl_completions_at(src, line, character)
                        .unwrap_or_else(wesl_intel::wesl_default_completions)
                } else {
                    completions_at(src, line, character)
                };
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": completions,
                });
                self.send_response(response)?;
            }
            "textDocument/hover" => {
                let (uri, src, line, character) = self.completion_context(msg.get("params"));
                let hover_text = if wesl_intel::is_wesl_uri(uri) {
                    wesl_intel::wesl_hover_at(src, line, character).unwrap_or_else(|| {
                        "**WESL/WGSL Module**\n\nEtalon shader module with conditional `@if` specialization and Prism validation.".to_string()
                    })
                } else {
                    hover_at(src, line, character)
                };
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "contents": {
                            "kind": "markdown",
                            "value": hover_text,
                        }
                    }
                });
                self.send_response(response)?;
            }
            "textDocument/codeAction" => {
                let mut actions = Vec::new();
                if let Some(params) = msg.get("params") {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let src = self.documents.get(uri).map(String::as_str).unwrap_or("");
                    if let Some(diags) = params
                        .pointer("/context/diagnostics")
                        .and_then(|v| v.as_array())
                    {
                        for d in diags {
                            if let Some(fix) =
                                d.pointer("/data/suggested_fix").and_then(|v| v.as_str())
                            {
                                let mut action = json!({
                                    "title": format!("Apply fix: {fix}"),
                                    "kind": "quickfix",
                                    "diagnostics": [d],
                                    "isPreferred": true,
                                });
                                if let Some(edit) = workspace_edit_for_fix(uri, d, src) {
                                    action["edit"] = edit;
                                }
                                actions.push(action);
                            }
                        }
                    }
                }
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": actions,
                });
                self.send_response(response)?;
            }
            "textDocument/formatting" => {
                let mut edits = Vec::new();
                if let Some(params) = msg.get("params") {
                    if let Some(uri) = params.pointer("/textDocument/uri").and_then(|v| v.as_str())
                    {
                        if let Some(text) = self.documents.get(uri) {
                            if let Ok(prog) = parse_program(text) {
                                let formatted = project_program(
                                    &prog,
                                    &ProjectOptions {
                                        indent: "  ".to_string(),
                                        blank_lines_between_decls: 1,
                                        max_line_width: 80,
                                    },
                                );
                                let (end_line, end_char) = offset_to_position(text, text.len());
                                edits.push(json!({
                                    "range": {
                                        "start": { "line": 0, "character": 0 },
                                        "end": { "line": end_line, "character": end_char }
                                    },
                                    "newText": formatted,
                                }));
                            }
                        }
                    }
                }
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": edits,
                });
                self.send_response(response)?;
            }
            _ => {
                // Unknown method — send method not found if it has an id.
                if let Some(id) = id {
                    let response = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32601, "message": "method not found" }
                    });
                    self.send_response(response)?;
                }
            }
        }
        Ok(())
    }

    fn completion_context<'a>(&'a self, params: Option<&'a Value>) -> (&'a str, &'a str, usize, usize) {
        let Some(params) = params else {
            return ("", "", 0, 0);
        };
        let uri = params
            .pointer("/textDocument/uri")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let src = self.documents.get(uri).map(String::as_str).unwrap_or("");
        let line = params
            .pointer("/position/line")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        let character = params
            .pointer("/position/character")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        (uri, src, line, character)
    }

    fn publish_diagnostics(&mut self, uri: &str) -> io::Result<()> {
        let diags = {
            let text = self.documents.get(uri).map(String::as_str).unwrap_or("");
            get_diagnostics_for_uri(uri, text, self.target)
        };
        self.send_notification(
            "textDocument/publishDiagnostics",
            json!({
                "uri": uri,
                "diagnostics": diags,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    #[test]
    fn lsp_message_framing() {
        let body = r#"{"jsonrpc":"2.0","method":"test"}"#;
        let framed = encode_message(body);
        assert!(framed.starts_with("Content-Length: "));
        assert!(framed.contains("\r\n\r\n"));
        assert!(framed.ends_with(body));

        // Round-trip: read it back.
        let mut reader = BufReader::new(Cursor::new(framed.as_bytes()));
        let msg = read_message(&mut reader).unwrap().unwrap();
        assert_eq!(msg, body);
    }

    #[test]
    fn initialize_response() {
        let input = encode_message(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output_str = String::from_utf8(output).unwrap();
        assert!(output_str.contains("vibe-lsp"));
        assert!(output_str.contains("capabilities"));
        assert!(output_str.contains("textDocumentSync"));
        assert!(output_str.contains("completionProvider"));
    }

    #[test]
    fn diagnostics_on_parse_error() {
        let bad_src = "fn main() { let x = ; }";
        let diags = get_diagnostics(bad_src);
        assert!(!diags.is_empty());
        assert!(diags[0].get("message").is_some());
        assert!(diags[0].get("range").is_some());
    }

    #[test]
    fn diagnostics_collect_more_than_one_function() {
        let src = "fn a() { return HID.poll(); }\nfn b() { return HID.poll(); }\nfn c() { return HID.poll(); }\n";
        let diags = get_diagnostics(src);
        assert!(
            diags.len() >= 3,
            "expected per-item diagnostics, got {}",
            diags.len()
        );
    }

    #[test]
    fn diagnostics_on_valid_program() {
        let good_src = "fn main() { return 42; }";
        let diags = get_diagnostics(good_src);
        assert!(diags.is_empty(), "expected no diagnostics, got {:?}", diags);
    }

    #[test]
    fn wasm_target_reports_native_bridge_requirement() {
        let input = format!(
            "{}{}",
            encode_message(
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"initializationOptions":{"vibeTarget":"wasm-standalone"}}}"#
            ),
            encode_message(
                r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///test.vibe","languageId":"vibe","version":1,"text":"using GraphDatabase;\nGraphDatabase.sparql(query);"}}}"#
            ),
        );
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("QDB0402"));
        assert!(output.contains("native-bridge"));
    }

    #[test]
    fn did_open_publishes_diagnostics() {
        let bad_src = "fn main() { let x = ; }";
        let body = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": "file:///test.vibe",
                    "languageId": "vibe",
                    "version": 1,
                    "text": bad_src,
                }
            }
        }))
        .unwrap();
        let input = encode_message(&body);
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output_str = String::from_utf8(output).unwrap();
        assert!(output_str.contains("publishDiagnostics"));
        assert!(output_str.contains("file:///test.vibe"));
    }

    #[test]
    fn completion_response() {
        let input = encode_message(
            r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///test.vibe"},"position":{"line":0,"character":0}}}"#,
        );
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output_str = String::from_utf8(output).unwrap();
        assert!(output_str.contains("cell"));
        assert!(output_str.contains("Animation"));
        assert!(output_str.contains("using"));
    }

    #[test]
    fn formatting_response() {
        let unformatted = "fn main(){return 42;}";
        let body = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": "file:///test.vibe",
                    "languageId": "vibe",
                    "version": 1,
                    "text": unformatted,
                }
            }
        }))
        .unwrap();
        let format_req = encode_message(
            r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///test.vibe"},"options":{"tabSize":2,"insertSpaces":true}}}"#,
        );
        let input = format!("{}{}", encode_message(&body), format_req);
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output_str = String::from_utf8(output).unwrap();
        assert!(output_str.contains("newText"));
    }

    #[test]
    fn shutdown_then_exit() {
        let shutdown = encode_message(r#"{"jsonrpc":"2.0","id":1,"method":"shutdown"}"#);
        let exit = encode_message(r#"{"jsonrpc":"2.0","method":"exit"}"#);
        let input = format!("{shutdown}{exit}");
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }
        let output_str = String::from_utf8(output).unwrap();
        assert!(output_str.contains("null"));
    }

    #[test]
    fn read_message_eof() {
        let mut reader = BufReader::new(Cursor::new(b""));
        let result = read_message(&mut reader).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn puppeteer_declarations_validate_and_nomenclature_warns() {
        let clean = r#"
            cohort canopy_branches {
                cohort_id: 2,
                diameter_min_m: 0.015,
                diameter_max_m: 0.060,
                matter_id: 4,
                wind_coupled: true,
            }
            direction aura ridge_breeze {
                origin: [0.0, 12.0, 0.0],
                influence_radius: 40.0,
                target_cohort_id: canopy_branches,
            }
        "#;
        let clean_diags = get_diagnostics(clean);
        assert!(clean_diags.is_empty(), "expected clean diagnostics, got {clean_diags:?}");

        let flagged = format!(
            "// Legacy 3D asset in a 3D scene (Living Form / Living World / Trueform / {})\nconst x = 1;\n",
            concat!("sover", "eign")
        );
        let diags = get_diagnostics(&flagged);
        assert_eq!(diags.len(), 6, "expected 6 warning diagnostics, got {diags:?}");
        assert!(diags.iter().all(|d| d["severity"] == 2));
        assert!(diags.iter().all(|d| d["source"] == "vibe-nomenclature"));
    }

    #[test]
    fn initialize_advertises_incremental_sync_and_applies_edits() {
        let init = encode_message(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
        let open = encode_message(&serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": "file:///inc.vibe",
                    "languageId": "vibe",
                    "version": 1,
                    "text": "fn main() { return 1; }",
                }
            }
        })).unwrap());
        let change = encode_message(&serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": "file:///inc.vibe", "version": 2 },
                "contentChanges": [{
                    "range": {
                        "start": { "line": 0, "character": 19 },
                        "end": { "line": 0, "character": 20 }
                    },
                    "text": "42"
                }]
            }
        })).unwrap());
        let bad_edit = encode_message(&serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": "file:///inc.vibe", "version": 3 },
                "contentChanges": [{
                    "range": {
                        "start": { "line": 0, "character": 19 },
                        "end": { "line": 0, "character": 21 }
                    },
                    "text": "+"
                }]
            }
        })).unwrap());
        let wesl_open = encode_message(&serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": "file:///test.wesl",
                    "languageId": "wesl",
                    "version": 1,
                    "text": "import unknown::missing;\nlet max_steps = 40u;\n"
                }
            }
        })).unwrap());

        let input = format!("{init}{open}{change}{bad_edit}{wesl_open}");
        let mut output = Vec::new();
        {
            let reader = BufReader::new(Cursor::new(input.as_bytes()));
            let writer = Cursor::new(&mut output);
            let mut server = LspServer::new(reader, writer);
            server.run().unwrap();
        }

        let mut reader = BufReader::new(Cursor::new(output.as_slice()));
        let init_msg: Value = serde_json::from_str(&read_message(&mut reader).unwrap().unwrap()).unwrap();
        assert_eq!(init_msg["result"]["capabilities"]["textDocumentSync"], 2);
        let d1: Value = serde_json::from_str(&read_message(&mut reader).unwrap().unwrap()).unwrap();
        assert_eq!(d1["params"]["diagnostics"].as_array().unwrap().len(), 0);
        let d2: Value = serde_json::from_str(&read_message(&mut reader).unwrap().unwrap()).unwrap();
        assert_eq!(d2["params"]["diagnostics"].as_array().unwrap().len(), 0);
        let d3: Value = serde_json::from_str(&read_message(&mut reader).unwrap().unwrap()).unwrap();
        assert!(!d3["params"]["diagnostics"].as_array().unwrap().is_empty());
        let d4: Value = serde_json::from_str(&read_message(&mut reader).unwrap().unwrap()).unwrap();
        let w_diags = d4["params"]["diagnostics"].as_array().unwrap();
        assert_eq!(w_diags.len(), 2);
        assert_eq!(w_diags[0]["code"], "WESL002");
        assert_eq!(w_diags[1]["code"], "WESL003");
    }

    #[test]
    fn incremental_edit_handles_crlf_line_endings() {
        let mut doc = "fn a() {}\r\nfn b() { return 1; }\r\n".to_string();
        apply_incremental_change(
            &mut doc,
            &json!({
                "range": {
                    "start": { "line": 0, "character": 99 },
                    "end": { "line": 0, "character": 99 }
                },
                "text": " // ok"
            }),
        );
        assert_eq!(doc, "fn a() {} // ok\r\nfn b() { return 1; }\r\n");
    }
}
