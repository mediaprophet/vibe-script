// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Static keyword, Puppeteer, stdlib v0.02, bundled vocab, and ABI extension
//! provider tables and lookup helpers backing `catalog_intel`.

use serde_json::{json, Value};
use vibe::extension_registry::ExtensionRegistry;
use vibe::vocab::{parse_chunk, VocabChunk};

pub(crate) const KEYWORDS: &[(&str, &str)] = &[
    ("cell", "Reactive cell declaration (`cell name := expr;`)"),
    ("fn", "Function declaration"),
    ("pure", "Pure effect modifier"),
    ("effect", "External effect modifier"),
    ("hot", "Hot zero-heap performance modifier"),
    ("cold", "Cold construction modifier"),
    ("using", "Lease a catalog family (`using Animation;`)"),
    ("requires", "Capability requirements clause"),
    ("import", "import \"vibe:0.1/math\" as math;"),
    ("prefix", "prefix p: <iri>;"),
    ("locale", "Opt-in keyword locale (`locale zh;`)"),
    ("present", "Presentation sheaf surface"),
    ("graph", "Embedded graph pattern"),
    (
        "graph?",
        "Embedded SPARQL ASK (fail-closed without GraphDatabase)",
    ),
    ("law", "law Name when expr => consequence;"),
    ("material", "material Name { ... }"),
    ("field", "field name: Type { ... }"),
    (
        "obligate",
        "Deontic obligation — lowers to DeonticLogic.evaluate when leased",
    ),
    (
        "permit",
        "Deontic permission — lowers to DeonticLogic.evaluate when leased",
    ),
    (
        "forbid",
        "Deontic prohibition — lowers to DeonticLogic.evaluate when leased",
    ),
    (
        "knows",
        "Epistemic knowledge — lowers to EpistemicLogic.evaluate when leased",
    ),
    (
        "believes",
        "Epistemic belief — lowers to EpistemicLogic.evaluate when leased",
    ),
    (
        "always",
        "LTL G(φ) — lowers to TemporalAndDescriptionLogic.ltl.globally when leased",
    ),
    (
        "eventually",
        "LTL F(φ) — lowers to TemporalAndDescriptionLogic.ltl.finally when leased",
    ),
    ("until", "LTL until"),
    (
        "bind",
        "Two-way bind: `bind a <-> b using Clamp[lo, hi] resolve latest;`",
    ),
    ("ease", "Tween easing name after `over duration ease name`"),
    (
        "spring",
        "Tween spring(stiffness, damping) after `over duration`",
    ),
    ("enum", "Algebraic enum declaration"),
    ("match", "Pattern match"),
    ("when", "Cell or law guard"),
    (
        "direction",
        "First-class Puppeteer `InstructiveDirectionEnvelope` (`direction aura|pulse name { ... }`; 64 B `align(16)` GPU uniform parcel)",
    ),
    (
        "aura",
        "Continuous ontological / physical state modulation mode (`DirectionMode::Aura = 0`) for `direction aura <name> { ... }`",
    ),
    (
        "pulse",
        "Discrete event / excitation impulse mode (`DirectionMode::Pulse = 1`) for `direction pulse <name> { ... }`",
    ),
    (
        "cohort",
        "First-class `StructuralCohortSelector` (`cohort name { diameter_min_m, diameter_max_m, matter_id, ... }`; 32 B `CohortDescriptor`)",
    ),
    (
        "wind_field",
        "First-class `CorrelatedWindField` (`wind_field name { cell_origin, cell_dimensions, grid_resolution, ... }`; 48 B `FluidPressureField`)",
    ),
];

/// Rich Puppeteer ABI types, cohort fields, and `STAGE-6:ACTUATE` symbols for completion & hover.
pub(crate) const PUPPETEER_SYMBOLS: &[(&str, u8, &str, &str)] = &[
    (
        "InstructiveDirectionEnvelope",
        22,
        "Frozen 64 B (`align(16)`) GPU uniform parcel for Puppeteer `aura`/`pulse` direction",
        "Layout: `origin_and_radius: [f32; 4]`, `wind_vector_and_gust: [f32; 4]`, `time_bounds_and_phase: [f32; 4]`, `cohort_mask_and_flags: [u32; 4]` (mode `0=aura`, `1=pulse`; `0xFFFF_FFFF` targets all cohorts).",
    ),
    (
        "StructuralCohortSelector",
        22,
        "Semantic & physical sub-part selector (`qhmc:StructuralCohortSelector`) lowered to 32 B `CohortDescriptor`",
        "Partitions entity sub-parts by physical diameter bands (`diameter_min_m`..`diameter_max_m`), `.m64` `matter_id`, flexural rigidity $EI \\propto r^4$, damping, and wind/acoustic/thermal flags.",
    ),
    (
        "CorrelatedWindField",
        22,
        "Unified multi-physics atmospheric field (`qdb:CorrelatedWindField`) lowered to 48 B `FluidPressureField`",
        "Drives aero-structural cohort drag, forced convective cooling $H = h_c(u)(T_s - T_a)$, latent cooling, particulates, `.qac` aero-acoustics, and Fresnel water glint from a single shared field.",
    ),
    (
        "diameter_min_m",
        5,
        "Minimum cross-sectional cohort diameter in metres (`f32 >= 0.0`)",
        "Lower bound of `CohortDescriptor` diameter band (supports SI quantities such as `15mm` or `0.015`). Must satisfy `0.0 <= diameter_min_m <= diameter_max_m`.",
    ),
    (
        "diameter_max_m",
        5,
        "Maximum cross-sectional cohort diameter in metres (`f32 >= diameter_min_m`)",
        "Upper bound of `CohortDescriptor` diameter band (e.g. `60mm` for secondary branch cohorts). Must satisfy `diameter_max_m >= diameter_min_m`.",
    ),
    (
        "matter_id",
        5,
        "Index into GPU-resident 64-byte aligned `.m64` `Matter64Record` storage buffer (`u32`)",
        "Binds a structural cohort directly to SI constitutive constants (density, Young's modulus, thermal capacity, emissivity) without unitless artist sliders.",
    ),
    (
        "cohort_id",
        5,
        "Addressable structural cohort identifier (`u32`; `0xFFFF_FFFF` or `\"all\"` targets all cohorts)",
        "Links `direction aura|pulse` envelopes (`target_cohort_id` / `cohort_id`) to declared `cohort` selectors and `qhmc:OntologicalIndex` cohort entries.",
    ),
    (
        "cohort_envelope_actuate",
        3,
        "Default `STAGE-6:ACTUATE` cohort/envelope actuation preset (replaces legacy `keyframe_blend`)",
        "Evaluates phase-lagged hierarchical cohort response driven by Puppeteer `aura`/`pulse` envelopes rather than baked per-vertex keyframes.",
    ),
    (
        "STAGE-6:ACTUATE",
        21,
        "Pipeline actuation stage — defaults to `cohort_envelope_actuate` over GPU-resident `CohortDescriptor` & `InstructiveDirectionEnvelope`",
        "Legacy `keyframe_blend` is decoupled into `vibe::animation::legacy_compat`; `STAGE-6:ACTUATE` defaults to cohort/envelope actuation.",
    ),
];

pub(crate) const WEB_RUNTIME_AND_CBOR_LD_BINDINGS: &[&str] = &[
    "cbor_ld.compress_iri",
    "cbor_ld.decode",
    "cbor_ld.encode",
    "cbor_ld.expand_term",
    "cbor_ld.ingest_json",
    "cbor_ld.provider_namespace",
    "cbor_ld.verify_deterministic",
    "form.can_redo",
    "form.can_undo",
    "form.checkpoint",
    "form.commit_defaults",
    "form.crdt_merge",
    "form.create",
    "form.diff",
    "form.field_is_dirty",
    "form.filter_disclosure",
    "form.from_cbor_ld",
    "form.from_provider_json",
    "form.get_group_value",
    "form.get_value",
    "form.is_dirty",
    "form.redo",
    "form.request_submit",
    "form.reset",
    "form.rollback_to",
    "form.set_value",
    "form.sign_submission",
    "form.to_cbor_ld",
    "form.to_quins",
    "form.to_rdf_turtle",
    "form.to_record",
    "form.to_url_params",
    "form.undo",
    "form.zk_prove_field",
    "input.apply_mask",
    "input.parse_coordinate",
    "input.parse_currency",
    "input.parse_duration",
    "input.parse_instant",
    "input.parse_quantity",
    "input.parse_uncertainty",
    "input.step",
    "layout.solve_flex",
    "layout.virtual_slice",
    "selection.replace_range",
    "selection.set_range",
    "ui.accordion_toggle",
    "ui.anchor_position",
    "ui.blur",
    "ui.combobox",
    "ui.control",
    "ui.dag_canvas",
    "ui.data_grid",
    "ui.dialog_close",
    "ui.dialog_open",
    "ui.focus",
    "ui.focus_next",
    "ui.hit_test",
    "ui.ink_pad",
    "ui.otp_input",
    "ui.patch",
    "ui.patch_batch",
    "ui.patch_to_cbor_ld",
    "ui.popover_toggle",
    "ui.projectional_editor",
    "ui.range_interval",
    "ui.rating",
    "ui.segmented_control",
    "ui.select_get_selected",
    "ui.select_persona",
    "ui.select_set_options",
    "ui.set_tri_state",
    "ui.show_picker",
    "ui.spectral_picker",
    "ui.splitter",
    "ui.stepper",
    "ui.tag_input",
    "ui.transfer_list",
    "ui.tree_select",
    "validate.check_field",
    "validate.check_form",
    "validate.cross_field",
    "validate.paraconsistent",
    "web.check_permit",
    "web.range_response",
    "web.response",
    "web.route_mail",
];

pub(crate) fn clinic_chunk() -> &'static VocabChunk {
    use std::sync::OnceLock;
    static CHUNK: OnceLock<VocabChunk> = OnceLock::new();
    CHUNK.get_or_init(|| {
        parse_chunk(include_bytes!(
            "../../../../qualiaDB/crates/vibe/fixtures/vocab/clinic.n3"
        ))
        .expect("bundled clinic vocab")
    })
}

pub(crate) fn stdlib_v2_all_bindings() -> impl Iterator<Item = &'static str> {
    vibe::stdlib_v2::REFLECT_AND_TYPES_BINDINGS
        .iter()
        .chain(vibe::stdlib_v2::NUM_AND_AUTODIFF_BINDINGS.iter())
        .chain(vibe::stdlib_v2::TEXT_AND_COLLECTIONS_BINDINGS.iter())
        .chain(vibe::stdlib_v2::TOPOLOGY_AND_MANIFOLD_BINDINGS.iter())
        .chain(WEB_RUNTIME_AND_CBOR_LD_BINDINGS.iter())
        .copied()
}

pub(crate) fn stage6_hover_at(src: &str, offset: usize) -> Option<String> {
    const TAG: &str = "STAGE-6:ACTUATE";
    let mut cursor = 0usize;
    while let Some(rel) = src[cursor..].find(TAG) {
        let start = cursor + rel;
        let end = start + TAG.len();
        if offset >= start && offset <= end {
            for (sym, _, detail, docs) in PUPPETEER_SYMBOLS {
                if *sym == TAG {
                    return Some(format!("**`{sym}`**\n\n{detail}\n\n{docs}"));
                }
            }
        }
        cursor = end;
    }
    None
}

pub(crate) fn vocab_hover(token: &str) -> Option<String> {
    let (pfx, local) = token.split_once(':')?;
    if local.is_empty() {
        return None;
    }
    let chunk = clinic_chunk();
    if !chunk.has_local(pfx, local) {
        return None;
    }
    let iri = chunk.expand(token)?;
    let term = chunk.terms.iter().find(|t| t.iri == iri)?;
    let label = term.label.as_deref().unwrap_or(local);
    let parents = if term.parents.is_empty() {
        String::new()
    } else {
        format!("\n\nParents: {}", term.parents.join(", "))
    };
    Some(format!(
        "**{label}**\n\n`{token}`\n\nIRI: `{iri}`{parents}\n\nVocab chunk (tree-shaken terms only; not the whole ontology)."
    ))
}

pub(crate) fn extension_provider_completions(prefix_before_dot: &str) -> Vec<Value> {
    let reg = ExtensionRegistry::with_builtin_providers();
    let mut out = Vec::new();
    for p in reg.iter_providers() {
        let d = p.descriptor();
        if d.short_alias == prefix_before_dot {
            for sub in d.sub_namespaces {
                out.push(json!({
                    "label": sub.name,
                    "kind": 9,
                    "detail": format!("ABI sub-namespace `{}.{}` (`{}`)", d.short_alias, sub.name, d.canonical_iri.iri),
                    "insertText": sub.name,
                }));
                for f in sub.functions {
                    let qualified = format!("{}.{}", sub.name, f.name);
                    out.push(json!({
                        "label": qualified,
                        "kind": 3,
                        "detail": format!("ABI function `{}.{}.{}` (`{}`)", d.short_alias, sub.name, f.name, f.canonical_iri.iri),
                        "insertText": format!("{}.{}", sub.name, f.name),
                        "documentation": format!(
                            "Canonical IRI: `{}`\nStable ID: `({}, {})` · Effects: `0x{:x}` · Max ticks: `{}`",
                            f.canonical_iri.iri,
                            f.stable_id.sub_namespace_id,
                            f.stable_id.func_id,
                            f.effects.0,
                            f.envelope.max_ticks
                        ),
                    }));
                }
            }
        } else if let Some((alias, sub_name)) = prefix_before_dot.split_once('.') {
            if d.short_alias == alias {
                for sub in d.sub_namespaces {
                    if sub.name == sub_name {
                        for f in sub.functions {
                            out.push(json!({
                                "label": f.name,
                                "kind": 3,
                                "detail": format!("ABI function `{}.{}.{}` (`{}`)", d.short_alias, sub.name, f.name, f.canonical_iri.iri),
                                "insertText": f.name,
                                "documentation": format!(
                                    "Canonical IRI: `{}`\nStable ID: `({}, {})` · Effects: `0x{:x}` · Max ticks: `{}`",
                                    f.canonical_iri.iri,
                                    f.stable_id.sub_namespace_id,
                                    f.stable_id.func_id,
                                    f.effects.0,
                                    f.envelope.max_ticks
                                ),
                            }));
                        }
                    }
                }
            }
        }
    }
    out
}

pub(crate) fn extension_provider_hover(token: &str) -> Option<String> {
    let reg = ExtensionRegistry::with_builtin_providers();
    for p in reg.iter_providers() {
        let d = p.descriptor();
        if token == d.short_alias || token == d.canonical_iri.iri {
            return Some(format!(
                "**`{}`** (`{}`)\n\nBuilt-in `vibescript-abi` zero-heap extension provider ({} sub-namespace(s), max `{}` ontology `NQuin48` records).",
                d.short_alias,
                d.canonical_iri.iri,
                d.sub_namespaces.len(),
                d.max_ontology_quins
            ));
        }
        for sub in d.sub_namespaces {
            let sub_path = format!("{}.{}", d.short_alias, sub.name);
            if token == sub_path {
                return Some(format!(
                    "**`{sub_path}`**\n\nSub-namespace `{}` (`sub_id = {}`) of ABI provider `{}` (`{}`).",
                    sub.name, sub.sub_id, d.short_alias, d.canonical_iri.iri
                ));
            }
            for f in sub.functions {
                let fn_path = format!("{}.{}.{}", d.short_alias, sub.name, f.name);
                if token == fn_path || token == f.canonical_iri.iri {
                    return Some(format!(
                        "**`{fn_path}`**\n\nCanonical IRI: `{}`\nStable ID: `({}, {})` · Output kind: `{:?}` (`{}` elems)\nEffects: `0x{:x}` · Max ticks: `{}` · Contract SHA-256 prefix: `{:02x}{:02x}{:02x}{:02x}…`",
                        f.canonical_iri.iri,
                        f.stable_id.sub_namespace_id,
                        f.stable_id.func_id,
                        f.output_kind,
                        f.required_output_elems,
                        f.effects.0,
                        f.envelope.max_ticks,
                        f.contract.contract_digest[0],
                        f.contract.contract_digest[1],
                        f.contract.contract_digest[2],
                        f.contract.contract_digest[3],
                    ));
                }
            }
        }
    }
    None
}
