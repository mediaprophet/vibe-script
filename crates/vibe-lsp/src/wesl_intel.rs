// Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

//! LSP completion, hover, and diagnostic forwarding for `.wesl`/`.wgsl` modules,
//! `@if` specialization flags, and coupled `aura`/`pulse` directives.

use serde_json::{json, Value};

pub const WESL_MODULES: &[(&str, &str)] = &[
    ("etalon::anvil::overrides", "Hardware profile pipeline override constants (18 Anvil overrides)."),
    ("etalon::std::containers", "Canonical 64 B / 48 B / 32 B / 16 B host-GPU ABI records."),
    ("etalon::std::math", "Safe vector normalization, octahedral encoding, PGA rotor/translation."),
    ("etalon::std::noise", "Deterministic integer-hashed procedural noise primitives."),
    ("etalon::std::color", "Oklab perceptual grading, AgX/ACES display mastering."),
    ("etalon::std::emf_core", "Stratified hero wavelengths and biophysical reflectance basis."),
    ("etalon::std::emf_optics", "Dispersive Cauchy/Sellmeier refraction and Stokes Fresnel."),
    ("etalon::std::emf_shifts", "Beer-Lambert transmittance, Airy thin-film, Planck radiance."),
    ("etalon::std::emf_observer", "Observer standpoint projections and RGBM/HDR packing."),
    ("etalon::std::emf", "Umbrella re-export of all 4 Etalon EMF layers."),
    ("etalon::std::pbr", "Energy-conserving spectral Cook-Torrance and SSS evaluation."),
    ("etalon::std::sdf_aa", "Anti-aliased SDF primitives and smooth boolean ops."),
    ("etalon::std::artistic_debug", "64 B display debug uniforms and diagnostic lens controls."),
    ("etalon::std::holographic", "Consolidated holographic raymarcher (`max_steps <= 31u`, flat vertex outputs, guarded Voronoi)."),
    ("etalon::std::glass_blur_separable", "Separable 1D glass blur with 12 KiB workgroup aprons and uniform Gaussian weights."),
    ("etalon::std::ddgi_blend", "Workgroup-tiled 8x8 octahedral DDGI irradiance and visibility blend."),
    ("etalon::std::qmsh_v2_unpack", "Parameterized 32/64-lane packed QMSH v2 meshlet compute unpacker."),
    ("etalon::out::webgl2_single_tu_compat_atlas", "Single-texture-unit WebGL2 Morton compat atlas sampler."),
    ("qinst::abi::frozen_records", "Frozen semantic capsule ABI structs (`Matter64Record`, `EmfWaveState`, `CohortDescriptor`, `FluidPressureField`, `InstructiveDirectionEnvelope`)."),
];

pub const WESL_FLAGS: &[(&str, &str)] = &[
    ("HOLO_STANDALONE", "Enable ADM geodesic deflection, log depth, and Epistemic Honesty Lens in `holographic.wesl`."),
    ("HOLO_ADM_GEODESIC", "Enable Schwarzschild null-geodesic ray deflection in `holographic.wesl`."),
    ("HOLO_LOG_DEPTH", "Enable logarithmic depth encoding (`1e-4 m` to `1e9 m`) in `holographic.wesl`."),
    ("HOLO_EPISTEMIC_LENS", "Enable Epistemic Honesty Lens shading modulation in `holographic.wesl`."),
    ("QMSH_LANE_32", "Select `@workgroup_size(32, 1, 1)` (2x16 sub-waves) instead of 64 lanes in `qmsh_v2_unpack.wesl`."),
    ("DDGI_SKIP_VISIBILITY", "Emit only `cs_blend_irradiance` and omit visibility atlas workgroup storage."),
    ("ENABLE_SHADER_F16", "Enable WGSL `f16` extension and `vec4<f16>` math helpers."),
    ("OBSERVER_GAMUT_REC2020", "Project observer tristimulus output into Rec.2020 linear gamut."),
    ("OBSERVER_FORCE_AVIAN_UV", "Enable UV-sensitive tetrachromatic observer sampling."),
    ("WEBGL2_MOBILE_FBO", "Lower read-only storage buffers to `RGBA32UI` `usampler2D` FBO path."),
];

pub const AURA_PULSE_DIRECTIVES: &[(&str, &str)] = &[
    ("surface.moisture", "Coupled substrate moisture `[0, 1]`: pore darkening, IOR 1.333 coat, micro-normal damping, evaporative cooling."),
    ("surface.temperature_k", "Surface thermodynamic temperature in Kelvin (K) coupled to `.m64` and LWIR emission."),
    ("surface.roughness", "Microfacet GGX roughness scalar `[0, 1]` modulated by wear or liquid films."),
    ("medium.dispersion", "Cauchy/Sellmeier chromatic dispersion coefficient for `.emf`/`.m64` dielectrics."),
    ("wind.gust_vec", "3D gust vector (m/s) feeding `InstructiveDirectionEnvelope` cohort actuation."),
    ("atmosphere.turbidity", "Aerosol turbidity coupling sky radiance, Rayleigh/Mie mist, and reflection roughness."),
    ("influence_radius", "Spatial falloff radius in metres for `aura`/`pulse` envelopes."),
    ("target_cohort_id", "Target `CohortDescriptor` index or `0xFFFF_FFFF` for broadcast."),
    ("decay_s", "Temporal decay constant in seconds for `pulse` wave packets."),
    ("phase_rad", "Initial harmonic phase offset in radians for coherent `pulse` modulation."),
];

const WESL_ATTRIBUTES: &[(&str, &str)] = &[
    ("@if", "Conditional WESL specialization block or declaration."),
    ("@elif", "Chained conditional WESL specialization branch."),
    ("@else", "Fallback conditional WESL specialization branch."),
    ("@workgroup_size", "Compute workgroup dimensions (prefer 32 or 64 lanes)."),
    ("@interpolate(flat)", "Disable interpolation across primitives for uniform/index attributes."),
    ("@compute", "Declare a compute shader entry point."),
    ("@vertex", "Declare a vertex shader entry point."),
    ("@fragment", "Declare a fragment shader entry point."),
];

pub fn is_wesl_uri(uri: &str) -> bool {
    let lower = uri.to_ascii_lowercase();
    lower.ends_with(".wesl") || lower.ends_with(".wgsl")
}

pub fn wesl_completions_at(src: &str, line: usize, character: usize) -> Option<Vec<Value>> {
    let offset = pos_to_byte(src, line, character);
    let prefix = &src[..offset.min(src.len())];
    let current_line = prefix.rsplit('\n').next().unwrap_or(prefix);
    let trimmed = current_line.trim_start();

    if trimmed.starts_with("import ") || trimmed.ends_with("import") {
        let items = WESL_MODULES
            .iter()
            .map(|(module, doc)| {
                json!({
                    "label": module,
                    "kind": 9,
                    "detail": "Etalon WESL module",
                    "documentation": doc,
                    "insertText": module,
                })
            })
            .collect();
        return Some(items);
    }

    if let Some(flag_ctx) = trimmed.rfind("@if(").or_else(|| trimmed.rfind("@elif(")) {
        let after = &trimmed[flag_ctx..];
        if !after.contains(')') {
            let items = WESL_FLAGS
                .iter()
                .map(|(flag, doc)| {
                    json!({
                        "label": flag,
                        "kind": 21,
                        "detail": "WESL `@if` specialization flag",
                        "documentation": doc,
                        "insertText": flag,
                    })
                })
                .collect();
            return Some(items);
        }
    }

    if trimmed.ends_with('@') {
        let items = WESL_ATTRIBUTES
            .iter()
            .map(|(attr, doc)| {
                json!({
                    "label": attr,
                    "kind": 14,
                    "detail": "WESL/WGSL attribute",
                    "documentation": doc,
                    "insertText": attr.trim_start_matches('@'),
                })
            })
            .collect();
        return Some(items);
    }

    if trimmed.starts_with("aura ")
        || trimmed.starts_with("pulse ")
        || trimmed.starts_with("surface.")
        || trimmed.starts_with("medium.")
        || trimmed.starts_with("wind.")
        || trimmed.starts_with("atmosphere.")
    {
        let items = AURA_PULSE_DIRECTIVES
            .iter()
            .map(|(prop, doc)| {
                json!({
                    "label": prop,
                    "kind": 10,
                    "detail": "Coupled `aura`/`pulse` directive",
                    "documentation": doc,
                    "insertText": prop,
                })
            })
            .collect();
        return Some(items);
    }

    None
}

pub fn wesl_default_completions() -> Vec<Value> {
    let mut out = Vec::with_capacity(WESL_MODULES.len() + WESL_FLAGS.len() + WESL_ATTRIBUTES.len());
    for (m, d) in WESL_MODULES {
        out.push(json!({ "label": m, "kind": 9, "detail": "Etalon WESL module", "documentation": d }));
    }
    for (f, d) in WESL_FLAGS {
        out.push(json!({ "label": f, "kind": 21, "detail": "WESL `@if` specialization flag", "documentation": d }));
    }
    for (a, d) in WESL_ATTRIBUTES {
        out.push(json!({ "label": a, "kind": 14, "detail": "WESL/WGSL attribute", "documentation": d }));
    }
    out
}

pub fn wesl_hover_at(src: &str, line: usize, character: usize) -> Option<String> {
    let offset = pos_to_byte(src, line, character);
    let token = token_at(src, offset);
    if token.is_empty() {
        return None;
    }

    let trimmed = token.trim_matches(|c: char| matches!(c, '(' | ')' | '{' | '}' | ';' | ','));
    for (module, doc) in WESL_MODULES {
        if *module == trimmed {
            return Some(format!("**`{module}`**\n\nEtalon WESL module.\n\n{doc}"));
        }
    }
    for (flag, doc) in WESL_FLAGS {
        if *flag == trimmed {
            return Some(format!(
                "**`{flag}`**\n\nWESL `@if` conditional compilation flag.\n\n{doc}"
            ));
        }
    }
    for (prop, doc) in AURA_PULSE_DIRECTIVES {
        if *prop == trimmed {
            return Some(format!(
                "**`{prop}`**\n\nCoupled `aura`/`pulse` spatial styling directive.\n\n{doc}"
            ));
        }
    }
    if trimmed == "max_steps" {
        return Some(
            "**`max_steps`**\n\nTDR safety invariant: every raymarch loop must enforce `max_steps <= 31u` (`< 32u`)."
                .to_string(),
        );
    }
    None
}

fn scrub_comments_and_strings(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut block_depth, mut in_str, mut in_line) = (0usize, 0usize, false, false);
    while i < b.len() {
        let ch = src[i..].chars().next().unwrap();
        let len = ch.len_utf8();
        if ch == '\n' { in_line = false; out.push('\n'); i += len; continue; }
        if in_line { out.push(' '); i += len; continue; }
        if in_str {
            if b[i] == b'\\' && i + 1 < b.len() {
                let esc = src[i + 1..].chars().next().unwrap();
                out.push(' ');
                if esc == '\n' { out.push('\n'); } else { out.push(' '); }
                i += 1 + esc.len_utf8();
                continue;
            }
            if b[i] == b'"' { in_str = false; }
            out.push(' '); i += len; continue;
        }
        if block_depth > 0 {
            if src[i..].starts_with("/*") { block_depth += 1; out.push_str("  "); i += 2; continue; }
            if src[i..].starts_with("*/") { block_depth -= 1; out.push_str("  "); i += 2; continue; }
            out.push(' '); i += len; continue;
        }
        if src[i..].starts_with("//") { in_line = true; out.push_str("  "); i += 2; continue; }
        if src[i..].starts_with("/*") { block_depth = 1; out.push_str("  "); i += 2; continue; }
        if b[i] == b'"' { in_str = true; out.push(' '); i += 1; continue; }
        out.push(ch); i += len;
    }
    out
}

pub fn wesl_diagnostics(src: &str, is_shader_doc: bool) -> Vec<Value> {
    let scrubbed = scrub_comments_and_strings(src);
    let mut diags = Vec::new();
    for (line_idx, line) in scrubbed.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        if let Some(at_pos) = trimmed.find("@if(").or_else(|| trimmed.find("@elif(")) {
            let directive = &trimmed[at_pos..];
            let open_paren = directive.find('(').unwrap_or(0);
            let mut depth = 0i32;
            let mut closed_at = None;
            for (idx, ch) in directive[open_paren..].char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            closed_at = Some(open_paren + idx);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            match closed_at {
                None => {
                    diags.push(make_diag(
                        line_idx,
                        0,
                        line.len(),
                        1,
                        "WESL001",
                        "unterminated `@if`/`@elif` condition parenthesis",
                    ));
                }
                Some(end) if directive[open_paren + 1..end].trim().is_empty() => {
                    diags.push(make_diag(
                        line_idx,
                        0,
                        line.len(),
                        1,
                        "WESL001",
                        "empty `@if`/`@elif` condition expression",
                    ));
                }
                _ => {}
            }
        }

        if is_shader_doc {
            if let Some(rest) = trimmed.strip_prefix("import ") {
                let path = rest.split('{').next().unwrap_or(rest);
                let path = path
                    .trim()
                    .trim_end_matches(';')
                    .trim_end_matches("::")
                    .trim();
                if !path.is_empty() && !is_known_wesl_import(path) {
                    diags.push(make_diag(
                        line_idx,
                        0,
                        line.len(),
                        2,
                        "WESL002",
                        &format!("unknown WESL module import `{path}`"),
                    ));
                }
            }
        }

        if let Some(steps) = extract_max_steps_literal(trimmed) {
            if steps >= 32 {
                diags.push(make_diag(
                    line_idx,
                    0,
                    line.len(),
                    1,
                    "WESL003",
                    &format!("raymarch `max_steps = {steps}u` violates TDR safety cap (`<= 31u`)"),
                ));
            }
        }
    }
    diags
}

/// Normalizes external diagnostics (e.g., from `wgsl-analyzer`) into LSP diagnostic payloads.
pub fn forward_external_wesl_diagnostics(external: &[Value]) -> Vec<Value> {
    external
        .iter()
        .filter_map(|item| {
            let message = item.get("message")?.as_str()?;
            let range = item.get("range").cloned().unwrap_or_else(|| {
                json!({
                    "start": { "line": 0, "character": 0 },
                    "end": { "line": 0, "character": 1 }
                })
            });
            let severity = item.get("severity").and_then(Value::as_u64).unwrap_or(1);
            let code = item
                .get("code")
                .cloned()
                .unwrap_or_else(|| json!("WGSL_ANALYZER"));
            Some(json!({
                "range": range,
                "severity": severity,
                "code": code,
                "source": "wgsl-analyzer",
                "message": message,
            }))
        })
        .collect()
}

fn is_known_wesl_import(path: &str) -> bool {
    WESL_MODULES.iter().any(|(known, _)| {
        *known == path || path.starts_with(&format!("{known}::"))
    })
}

fn extract_max_steps_literal(line: &str) -> Option<u32> {
    let idx = line.find("max_steps")?;
    let after = line[idx + "max_steps".len()..].trim_start();
    let after = if let Some(rest) = after.strip_prefix(':') {
        let eq = rest.find('=')?;
        rest[eq + 1..].trim_start()
    } else {
        after.strip_prefix('=')?.trim_start()
    };
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn make_diag(
    line: usize,
    start_char: usize,
    end_char: usize,
    severity: u8,
    code: &str,
    message: &str,
) -> Value {
    json!({
        "range": {
            "start": { "line": line, "character": start_char },
            "end": { "line": line, "character": end_char.max(start_char + 1) }
        },
        "severity": severity,
        "code": code,
        "source": "vibe-lsp-wesl",
        "message": message,
    })
}

fn pos_to_byte(src: &str, line: usize, character: usize) -> usize {
    let mut cur_line = 0usize;
    let mut cur_char = 0usize;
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

fn token_at(src: &str, offset: usize) -> &str {
    let bytes = src.as_bytes();
    if bytes.is_empty() {
        return "";
    }
    let is_tok = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'@');
    let mut i = offset.min(bytes.len() - 1);
    if !is_tok(bytes[i]) && i > 0 && is_tok(bytes[i - 1]) {
        i -= 1;
    }
    if !is_tok(bytes[i]) {
        return "";
    }
    let mut start = i;
    while start > 0 && is_tok(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = i + 1;
    while end < bytes.len() && is_tok(bytes[end]) {
        end += 1;
    }
    &src[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wesl_import_flag_and_aura_completions_work() {
        let imports = wesl_completions_at("import ", 0, 7).expect("import completions");
        assert!(imports
            .iter()
            .any(|v| v["label"] == "etalon::std::holographic"));
        assert!(imports
            .iter()
            .any(|v| v["label"] == "etalon::std::qmsh_v2_unpack"));

        let flags = wesl_completions_at("@if(HOLO", 0, 8).expect("@if flag completions");
        assert!(flags.iter().any(|v| v["label"] == "HOLO_STANDALONE"));
        assert!(flags.iter().any(|v| v["label"] == "QMSH_LANE_32"));

        let aura = wesl_completions_at("aura surface.", 0, 13).expect("aura completions");
        assert!(aura.iter().any(|v| v["label"] == "surface.moisture"));
    }

    #[test]
    fn wesl_hover_and_diagnostics_enforce_tdr_and_imports() {
        let hover = wesl_hover_at("import etalon::std::glass_blur_separable;", 0, 16)
            .expect("module hover");
        assert!(hover.contains("12 KiB"));

        let src = "@if()\nimport unknown::missing::mod;\nlet max_steps = 42u;\n";
        let diags = wesl_diagnostics(src, true);
        assert_eq!(diags.len(), 3);
        assert_eq!(diags[0]["code"], "WESL001");
        assert_eq!(diags[1]["code"], "WESL002");
        assert_eq!(diags[2]["code"], "WESL003");

        let ok = wesl_diagnostics(
            "@if(HOLO_STANDALONE)\nimport etalon::std::holographic;\nlet max_steps = 31u;\n",
            true,
        );
        assert!(ok.is_empty(), "unexpected diagnostics: {ok:?}");

        let forwarded = forward_external_wesl_diagnostics(&[json!({
            "message": "type mismatch",
            "severity": 1,
            "code": "E0308",
            "range": { "start": { "line": 2, "character": 4 }, "end": { "line": 2, "character": 9 } }
        })]);
        assert_eq!(forwarded.len(), 1);
        assert_eq!(forwarded[0]["source"], "wgsl-analyzer");
        assert_eq!(forwarded[0]["code"], "E0308");
        let ignored = "/* @if()\nlet max_steps = 99u; */\nlet s = \"import bad::mod; let max_steps = 64u;\";\n// @if(\n";
        assert!(wesl_diagnostics(ignored, true).is_empty());
    }
}
