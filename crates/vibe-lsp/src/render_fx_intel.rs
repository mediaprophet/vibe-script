// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Completion and hover intelligence for the 19 canonical `vibescript-abi`
//! `render_fx_sdk` descriptors (`render.*`, `fx.*`, `look.*`, `mat.emissive`,
//! `material.*`, `surface.wesl_graph`) and the 7 compact effect capability
//! schemas mirrored from `qualia_core_db::render::fx_schema`.

use serde_json::{json, Value};

pub(crate) struct FxParamDoc {
    pub schema_id: &'static str,
    pub param: &'static str,
    pub qudt_unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub summary: &'static str,
}

/// Exact 19 canonical descriptors mirrored from `vibescript_abi::render_fx_sdk`.
pub(crate) const RENDER_FX_SYMBOLS: &[(&str, u8, &str, &str)] = &[
    // render.* (sub_id = 0)
    (
        "render.capabilities",
        3,
        "render.capabilities()->Record — Hardware/backend capabilities (`HARDWARE_IO`, deterministic)",
        "IRI: `https://ns.webizen.org/vibe/render#capabilities`. Queries backend-agnostic tri-target 3D capabilities across Native, WebGPU, and WebGL2.",
    ),
    (
        "render.frame_stats",
        3,
        "render.frame_stats()->Record — Live frame timing and budget stats (`HARDWARE_IO`, external)",
        "IRI: `https://ns.webizen.org/vibe/render#frame_stats`. Reports non-deterministic external frame counters for diagnostics and profiling.",
    ),
    // fx.* (sub_id = 1)
    (
        "fx.pass",
        3,
        "fx.pass(String,Record)->Record — Pure effect pass descriptor (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/fx#pass`. Declares one typed effect pass with calibrated QUDT parameters under active scope budgets.",
    ),
    (
        "fx.group",
        3,
        "fx.group(String,List,Record)->Record — Ordered effect pass group (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/fx#group`. Composes passes into a named deterministic group with shared group parameters.",
    ),
    (
        "fx.preset",
        3,
        "fx.preset(String,Record)->Record — Named reusable effect preset (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/fx#preset`. Binds validated effect parameters into a reusable preset record.",
    ),
    (
        "fx.scatter_field",
        3,
        "fx.scatter_field(Record)->Record — Procedural Poisson-disk scatter field (`PURE_COMPUTE`, 7 QUDT params)",
        "IRI: `https://ns.webizen.org/vibe/fx#scatter_field`. Params: `density_per_m2`, `min_spacing_m`, `max_slope_deg`, `elevation_min_m`, `elevation_max_m`, `scale_jitter`, `align_to_normal`.",
    ),
    (
        "fx.stylesheet",
        3,
        "fx.stylesheet(Record,List)->Record — Declarative effect stylesheet (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/fx#stylesheet`. Applies ordered effect rules across scopes (`Asset`, `Material`, `Scene`, `World`, `Camera`, `PreviewRig`).",
    ),
    // look.* (sub_id = 2)
    (
        "look.stack",
        3,
        "look.stack(List)->Record — Ordered display-referred look stack (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/look#stack`. Chains look transforms deterministically before presentation output.",
    ),
    (
        "look.style",
        3,
        "look.style(String,Record)->Record — Display-referred stylistic treatment selector (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/look#style`. Selects `StylizedRamp`, cel bands, ink contours, hatching, and rim lighting under `FxParamSpec` bounds.",
    ),
    (
        "look.motion_blur",
        3,
        "look.motion_blur(Record)->Record — Physical shutter motion blur (`PURE_COMPUTE`, tolerance)",
        "IRI: `https://ns.webizen.org/vibe/look#motion_blur`. Configures velocity-based shutter integration bounded by camera shutter duration.",
    ),
    (
        "look.bloom",
        3,
        "look.bloom(Record)->Record — Energy-bounded lens bloom (`PURE_COMPUTE`, tolerance)",
        "IRI: `https://ns.webizen.org/vibe/look#bloom`. Configures thresholded HDR bloom energy fraction and EV threshold.",
    ),
    (
        "look.lens_optics",
        3,
        "look.lens_optics(Record)->Record — Physical camera lens optics (`PURE_COMPUTE`, tolerance)",
        "IRI: `https://ns.webizen.org/vibe/look#lens_optics`. Configures aperture f-stop, focal length, focus distance, and optical aberrations.",
    ),
    (
        "look.color_grade",
        3,
        "look.color_grade(Record)->Record — Display-referred color grading (`PURE_COMPUTE`, tolerance)",
        "IRI: `https://ns.webizen.org/vibe/look#color_grade`. Applies bounded exposure, white balance, and grading transforms.",
    ),
    (
        "look.tonemap",
        3,
        "look.tonemap(String,Record)->Record — HDR-to-display tonemapping operator (`PURE_COMPUTE`, tolerance)",
        "IRI: `https://ns.webizen.org/vibe/look#tonemap`. Selects a named tonemapping curve with validated parameters.",
    ),
    (
        "look.preview_rig",
        3,
        "look.preview_rig(Record)->Record — Look-dev preview rig scope (`PURE_COMPUTE`; stripped in `EffectScope::Realm`)",
        "IRI: `https://ns.webizen.org/vibe/look#preview_rig`. Scopes exposure, fog, cloud preview, and NPR inspection parameters without mutating authored asset graphs. Automatically and deterministically stripped in `EffectScope::Realm`.",
    ),
    // material.* (sub_id = 3)
    (
        "mat.emissive",
        3,
        "mat.emissive(F64,F64,F64,String,String,F64)->Record — Calibrated emissive slab descriptor (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/material#emissive`. Params: `luminance_nits`, `color_temp_k`, `area_m2`, `spectral_emf`, `emissive_role` (defaults to `appearance_only`), `strobe_hz` (`<= HARDING_MAX_HZ`).",
    ),
    (
        "material.slab",
        3,
        "material.slab(Record)->Record — Fixed 64 B `.10d` `MAT6` layered slab descriptor (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/material#slab`. Supports `BaseSubstrate`, `Coating`, `Emissive`, `PorousFilm`, `StylizedRamp`, `OrganicCanopy` (`1..=4` slabs per material; `MAT5` 576 B preserved). Binds constitutive constants via parameter `matter_id` (index into `.m64` `Matter64Record`).",
    ),
    (
        "material.variant",
        3,
        "material.variant(String,Record)->Record — Named material variant override (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/material#variant`. Declares a scoped parameter override variant derived from a base material.",
    ),
    // surface.* (sub_id = 4)
    (
        "surface.wesl_graph",
        3,
        "surface.wesl_graph(Record,Record)->Record — Modular WESL surface shader graph (`PURE_COMPUTE`)",
        "IRI: `https://ns.webizen.org/vibe/surface#wesl_graph`. Bounded pure node DAG lowered through `etalon-wgsl-forge` targeting `MAT6` 64-byte layered slabs verified against Prism `Layouter`.",
    ),
];

/// Capability schema overview entries mirrored from `qualia_core_db::render::fx_schema`.
const FX_SCHEMA_SYMBOLS: &[(&str, &str, &str)] = &[
    (
        "volumetric_clouds_4d",
        "4D volumetric clouds capability schema (6 QUDT params)",
        "Params: `coverage`, `density_kg_m3`, `base_altitude_m`, `thickness_m`, `anisotropy_g`, `wind_advection_mps`.",
    ),
    (
        "froxel_volumetric_fog",
        "Froxel volumetric fog capability schema (5 QUDT params)",
        "Params: `extinction_per_m`, `scattering_albedo`, `phase_g`, `height_falloff_per_m`, `max_distance_m`.",
    ),
    (
        "water_hydrology",
        "Optical water and hydrology capability schema (7 QUDT params)",
        "Params: `depth_m`, `flow_velocity_mps`, `chlorophyll_mg_m3`, `turbidity_ntu`, `cdom_absorption_per_m`, `wave_steepness`, `ior`.",
    ),
    (
        "procedural_scatter",
        "Procedural Poisson-disk scatter capability schema (7 QUDT params)",
        "Params: `density_per_m2`, `min_spacing_m`, `max_slope_deg`, `elevation_min_m`, `elevation_max_m`, `scale_jitter`, `align_to_normal`.",
    ),
    (
        "emissive_lighting",
        "Emissive lighting capability schema (6 QUDT params; `role` defaults to `0 = appearance_only`)",
        "Params: `role`, `unit_mode`, `intensity`, `color_temp_k`, `falloff_radius_m`, `direct_shadow_bias`.",
    ),
    (
        "post_optics_camera",
        "Physical post-optics camera capability schema (8 QUDT params)",
        "Params: `exposure_ev`, `aperture_fstop`, `shutter_s`, `focal_length_mm`, `focus_distance_m`, `bloom_intensity`, `bloom_threshold_ev`, `white_balance_k`.",
    ),
    (
        "stylized_npr",
        "Stylized NPR shading capability schema (5 QUDT params)",
        "Params: `cel_band_count`, `cel_softness`, `ink_width_px`, `hatch_density`, `rim_strength`.",
    ),
];

const fn fp(
    schema_id: &'static str,
    param: &'static str,
    qudt_unit: &'static str,
    min: f32,
    max: f32,
    default: f32,
    summary: &'static str,
) -> FxParamDoc {
    FxParamDoc {
        schema_id,
        param,
        qudt_unit,
        min,
        max,
        default,
        summary,
    }
}

pub(crate) const FX_PARAM_DOCS: &[FxParamDoc] = &[
    // volumetric_clouds_4d (6)
    fp("volumetric_clouds_4d", "coverage", "unit:UNITLESS", 0.0, 1.0, 0.45, "Fractional sky cloud cover"),
    fp("volumetric_clouds_4d", "density_kg_m3", "unit:KiloGM-PER-M3", 0.0, 0.05, 0.004, "Condensed liquid water density"),
    fp("volumetric_clouds_4d", "base_altitude_m", "unit:M", 100.0, 12000.0, 1800.0, "Cloud deck lower altitude"),
    fp("volumetric_clouds_4d", "thickness_m", "unit:M", 100.0, 8000.0, 2200.0, "Vertical cloud slab thickness"),
    fp("volumetric_clouds_4d", "anisotropy_g", "unit:UNITLESS", -0.9, 0.95, 0.6, "Henyey-Greenstein scattering anisotropy"),
    fp("volumetric_clouds_4d", "wind_advection_mps", "unit:M-PER-SEC", 0.0, 80.0, 8.0, "4D cloud drift velocity"),
    // froxel_volumetric_fog (5)
    fp("froxel_volumetric_fog", "extinction_per_m", "unit:PER-M", 0.0, 0.5, 0.008, "Volumetric extinction coefficient"),
    fp("froxel_volumetric_fog", "scattering_albedo", "unit:UNITLESS", 0.0, 1.0, 0.85, "Single-scattering aerosol albedo"),
    fp("froxel_volumetric_fog", "phase_g", "unit:UNITLESS", -0.9, 0.95, 0.45, "Froxel phase-function forward bias"),
    fp("froxel_volumetric_fog", "height_falloff_per_m", "unit:PER-M", 0.0, 1.0, 0.02, "Exponential vertical density falloff"),
    fp("froxel_volumetric_fog", "max_distance_m", "unit:M", 10.0, 10000.0, 1500.0, "Froxel frustum far distance"),
    // water_hydrology (7)
    fp("water_hydrology", "depth_m", "unit:M", 0.01, 500.0, 2.5, "Mean column water depth"),
    fp("water_hydrology", "flow_velocity_mps", "unit:M-PER-SEC", 0.0, 20.0, 0.8, "Channel flow speed"),
    fp("water_hydrology", "chlorophyll_mg_m3", "unit:MilliGM-PER-M3", 0.0, 100.0, 1.2, "Phytoplankton chlorophyll concentration"),
    fp("water_hydrology", "turbidity_ntu", "unit:UNITLESS", 0.0, 200.0, 4.0, "Suspended particulate turbidity (NTU)"),
    fp("water_hydrology", "cdom_absorption_per_m", "unit:PER-M", 0.0, 10.0, 0.3, "Colored dissolved organic matter absorption"),
    fp("water_hydrology", "wave_steepness", "unit:UNITLESS", 0.0, 1.0, 0.25, "Surface capillary/gravity wave steepness"),
    fp("water_hydrology", "ior", "unit:UNITLESS", 1.0, 1.5, 1.333, "Optical refractive index of water"),
    // procedural_scatter (7)
    fp("procedural_scatter", "density_per_m2", "unit:PER-M2", 0.0, 1000.0, 4.0, "Target instance areal density"),
    fp("procedural_scatter", "min_spacing_m", "unit:M", 0.05, 100.0, 0.8, "Poisson-disk exclusion radius"),
    fp("procedural_scatter", "max_slope_deg", "unit:DEG", 0.0, 90.0, 35.0, "Maximum surface slope for placement"),
    fp("procedural_scatter", "elevation_min_m", "unit:M", -500.0, 9000.0, 0.0, "Lower elevation admission bound"),
    fp("procedural_scatter", "elevation_max_m", "unit:M", -500.0, 9000.0, 2400.0, "Upper elevation admission bound"),
    fp("procedural_scatter", "scale_jitter", "unit:UNITLESS", 0.0, 1.0, 0.25, "Deterministic scale variation fraction"),
    fp("procedural_scatter", "align_to_normal", "unit:UNITLESS", 0.0, 1.0, 0.2, "Blend between world-up and surface normal"),
    // emissive_lighting (6)
    fp("emissive_lighting", "role", "unit:UNITLESS", 0.0, 3.0, 0.0, "0=appearance_only (default), 1=direct_ltc, 2=gi_only, 3=full_coupled"),
    fp("emissive_lighting", "unit_mode", "unit:UNITLESS", 0.0, 2.0, 0.0, "0=nits, 1=Kelvin, 2=spectral"),
    fp("emissive_lighting", "intensity", "unit:CD-PER-M2", 0.0, 1_000_000.0, 0.0, "Emissive radiance magnitude"),
    fp("emissive_lighting", "color_temp_k", "unit:K", 1000.0, 20000.0, 6500.0, "Blackbody correlated color temperature"),
    fp("emissive_lighting", "falloff_radius_m", "unit:M", 0.05, 500.0, 5.0, "Coupled lighting influence cutoff radius"),
    fp("emissive_lighting", "direct_shadow_bias", "unit:UNITLESS", 0.0, 1.0, 0.05, "Shadow self-intersection bias factor"),
    // post_optics_camera (8)
    fp("post_optics_camera", "exposure_ev", "unit:UNITLESS", -12.0, 12.0, 0.0, "Manual exposure compensation (EV)"),
    fp("post_optics_camera", "aperture_fstop", "unit:UNITLESS", 0.95, 32.0, 5.6, "Lens f-number controlling DoF"),
    fp("post_optics_camera", "shutter_s", "unit:SEC", 0.0001, 1.0, 0.016667, "Shutter integration duration"),
    fp("post_optics_camera", "focal_length_mm", "unit:MilliM", 12.0, 400.0, 35.0, "35mm-equivalent focal length"),
    fp("post_optics_camera", "focus_distance_m", "unit:M", 0.2, 10000.0, 10.0, "Optical focal plane distance"),
    fp("post_optics_camera", "bloom_intensity", "unit:UNITLESS", 0.0, 1.0, 0.08, "Physically-bounded lens bloom energy fraction"),
    fp("post_optics_camera", "bloom_threshold_ev", "unit:UNITLESS", 0.0, 10.0, 1.2, "EV luminance threshold above middle grey"),
    fp("post_optics_camera", "white_balance_k", "unit:K", 2000.0, 12000.0, 6500.0, "Display-referred white balance temperature"),
    // stylized_npr (5)
    fp("stylized_npr", "cel_band_count", "unit:NUM", 2.0, 8.0, 3.0, "Discrete quantized shading ramp bands"),
    fp("stylized_npr", "cel_softness", "unit:UNITLESS", 0.0, 1.0, 0.08, "Transition feather width between bands"),
    fp("stylized_npr", "ink_width_px", "unit:UNITLESS", 0.0, 8.0, 1.5, "Screen-space contour ink stroke width"),
    fp("stylized_npr", "hatch_density", "unit:UNITLESS", 0.0, 1.0, 0.0, "Cross-hatching shadow overlay density"),
    fp("stylized_npr", "rim_strength", "unit:UNITLESS", 0.0, 1.0, 0.25, "Silhouette Fresnel rim highlight weight"),
];

/// Return all canonical descriptor, capability schema, and parameter completions.
pub(crate) fn render_fx_completions() -> Vec<Value> {
    let mut out = Vec::with_capacity(
        RENDER_FX_SYMBOLS.len() + FX_SCHEMA_SYMBOLS.len() + FX_PARAM_DOCS.len(),
    );
    for &(label, kind, detail, docs) in RENDER_FX_SYMBOLS {
        out.push(json!({
            "label": label,
            "kind": kind,
            "detail": detail,
            "documentation": docs,
            "insertText": label,
        }));
    }
    for &(label, detail, docs) in FX_SCHEMA_SYMBOLS {
        out.push(json!({
            "label": label,
            "kind": 9,
            "detail": detail,
            "documentation": docs,
            "insertText": label,
        }));
    }
    for d in FX_PARAM_DOCS {
        out.push(json!({
            "label": format!("{}.{}", d.schema_id, d.param),
            "kind": 5,
            "detail": format!("{} [{}..={}] (default {})", d.qudt_unit, d.min, d.max, d.default),
            "documentation": format!("{}\n\nSchema: `{}` · Unit: `{}`", d.summary, d.schema_id, d.qudt_unit),
            "insertText": d.param,
        }));
    }
    out
}

/// Return namespace-scoped completions when typing `<prefix>.` (e.g. `fx.`, `look.`, `water_hydrology.`).
pub(crate) fn render_fx_dot_completions(prefix_before_dot: &str) -> Vec<Value> {
    let ns_prefix = format!("{prefix_before_dot}.");
    let mut out = Vec::new();
    for &(label, kind, detail, docs) in RENDER_FX_SYMBOLS {
        if let Some(member) = label.strip_prefix(&ns_prefix) {
            out.push(json!({
                "label": member,
                "kind": kind,
                "detail": detail,
                "documentation": docs,
                "insertText": member,
            }));
        }
    }
    let schema_key = prefix_before_dot
        .strip_prefix("fx.")
        .unwrap_or(prefix_before_dot);
    let schema_alias = match schema_key {
        "scatter_field" => "procedural_scatter",
        "emissive" => "emissive_lighting",
        "style" => "stylized_npr",
        other => other,
    };
    for d in FX_PARAM_DOCS {
        if d.schema_id == schema_alias {
            out.push(json!({
                "label": d.param,
                "kind": 5,
                "detail": format!("{} [{}..={}] (default {})", d.qudt_unit, d.min, d.max, d.default),
                "documentation": format!("{}\n\nSchema: `{}` · Unit: `{}`", d.summary, d.schema_id, d.qudt_unit),
                "insertText": d.param,
            }));
        }
    }
    out
}

/// Return markdown hover documentation for canonical descriptors, schemas, and params.
pub(crate) fn render_fx_hover(symbol: &str) -> Option<String> {
    for &(label, _, detail, docs) in RENDER_FX_SYMBOLS {
        if label == symbol {
            return Some(format!("**`{label}`**\n\n{detail}\n\n{docs}"));
        }
    }
    for &(label, detail, docs) in FX_SCHEMA_SYMBOLS {
        if label == symbol {
            return Some(format!("**`{label}`**\n\n{detail}\n\n{docs}"));
        }
    }
    let lookup = symbol.strip_prefix("fx.").unwrap_or(symbol);
    if let Some((raw_schema, param)) = lookup.split_once('.') {
        let schema = match raw_schema {
            "scatter_field" => "procedural_scatter",
            "emissive" => "emissive_lighting",
            "style" => "stylized_npr",
            other => other,
        };
        if let Some(d) = FX_PARAM_DOCS
            .iter()
            .find(|p| p.schema_id == schema && p.param == param)
        {
            return Some(format!(
                "**`{}.{}`**\n\n{}\n\nQUDT Unit: `{}` · Safe range: `[{}..={}]` · Default: `{}`",
                d.schema_id, d.param, d.summary, d.qudt_unit, d.min, d.max, d.default
            ));
        }
    }
    if let Some(d) = FX_PARAM_DOCS.iter().find(|p| p.param == symbol) {
        return Some(format!(
            "**`{}`** (`{}`)\n\n{}\n\nQUDT Unit: `{}` · Safe range: `[{}..={}]` · Default: `{}`",
            d.param, d.schema_id, d.summary, d.qudt_unit, d.min, d.max, d.default
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANONICAL_DESCRIPTORS: &[&str] = &[
        "render.capabilities",
        "render.frame_stats",
        "fx.pass",
        "fx.group",
        "fx.preset",
        "fx.scatter_field",
        "fx.stylesheet",
        "look.stack",
        "look.style",
        "look.motion_blur",
        "look.bloom",
        "look.lens_optics",
        "look.color_grade",
        "look.tonemap",
        "look.preview_rig",
        "mat.emissive",
        "material.slab",
        "material.variant",
        "surface.wesl_graph",
    ];

    #[test]
    fn matches_all_19_canonical_descriptors_and_seven_schemas() {
        assert_eq!(RENDER_FX_SYMBOLS.len(), 19);
        for &name in CANONICAL_DESCRIPTORS {
            assert!(
                RENDER_FX_SYMBOLS.iter().any(|&(label, _, _, _)| label == name),
                "missing canonical descriptor `{name}`"
            );
            assert!(render_fx_hover(name).is_some(), "missing hover for `{name}`");
        }
        for stale in [
            "render.frame_graph",
            "render.quality_profile",
            "material.mat6_slab",
            "material.matter_id",
        ] {
            assert!(
                !RENDER_FX_SYMBOLS.iter().any(|&(label, _, _, _)| label == stale),
                "stale non-canonical symbol `{stale}` must be removed"
            );
        }

        assert_eq!(FX_PARAM_DOCS.len(), 6 + 5 + 7 + 7 + 6 + 8 + 5);
        assert!(render_fx_dot_completions("fx").iter().any(|v| v["label"] == "scatter_field"));
        assert!(render_fx_dot_completions("render").iter().any(|v| v["label"] == "capabilities"));
        assert!(render_fx_dot_completions("material").iter().any(|v| v["label"] == "slab"));

        let scatter_dots = render_fx_dot_completions("fx.scatter_field");
        assert_eq!(scatter_dots.len(), 7);
        assert!(scatter_dots.iter().any(|v| v["label"] == "min_spacing_m"));

        assert!(render_fx_hover("surface.wesl_graph").unwrap().contains("MAT6"));
        assert!(render_fx_hover("mat.emissive").unwrap().contains("appearance_only"));
        assert!(render_fx_hover("look.preview_rig").unwrap().contains("EffectScope::Realm"));
        assert!(render_fx_hover("look.style").is_some());
        assert!(render_fx_hover("fx.post_optics_camera.focal_length_mm")
            .unwrap()
            .contains("unit:MilliM"));
        assert!(render_fx_hover("render.does_not_exist").is_none());
    }
}
