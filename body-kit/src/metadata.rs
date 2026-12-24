//! Helpers for embedding and validating `plugin-metadata.json` (`schema: 2`) in `discover_meta()`.

use monoharness_protocol::{
    AssistantScope, MAX_ICON_SVG_BYTES, PluginConfigField, PluginVisualMetadata,
};
use serde_json::{Map, Value};

/// Validates an inline `icon_svg` string for size, structure, and XSS safety.
pub fn validate_icon_svg(svg: &str) -> Result<(), String> {
    let trimmed = svg.trim();
    if trimmed.is_empty() {
        return Err("icon_svg must not be empty".to_owned());
    }
    if trimmed.len() > MAX_ICON_SVG_BYTES {
        return Err(format!(
            "icon_svg exceeds {MAX_ICON_SVG_BYTES} bytes (got {} bytes)",
            trimmed.len()
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("<svg") || !lower.ends_with("</svg>") {
        return Err("icon_svg must be a self-contained <svg ...>...</svg> element".to_owned());
    }
    if !trimmed.contains("http://www.w3.org/2000/svg") {
        return Err("icon_svg must declare xmlns=\"http://www.w3.org/2000/svg\"".to_owned());
    }
    if !lower.contains("viewbox=") {
        return Err("icon_svg must declare a viewBox attribute".to_owned());
    }
    if lower.contains("<script")
        || lower.contains("<foreignobject")
        || lower.contains("javascript:")
    {
        return Err("icon_svg contains forbidden active content".to_owned());
    }
    if has_inline_event_handler(&lower) {
        return Err("icon_svg must not contain inline on* event handlers".to_owned());
    }
    Ok(())
}

fn has_inline_event_handler(lower_svg: &str) -> bool {
    let bytes = lower_svg.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        let prev_is_ws = i == 0 || bytes[i - 1].is_ascii_whitespace();
        if prev_is_ws
            && bytes[i] == b'o'
            && bytes[i + 1] == b'n'
            && bytes[i + 2].is_ascii_alphabetic()
        {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Parses [`PluginVisualMetadata`] from a raw `plugin-metadata.json` string. The summary of each
/// language comes from `locales`.
pub fn parse_plugin_visual_metadata(
    raw_metadata_json: &str,
) -> Result<PluginVisualMetadata, serde_json::Error> {
    let root: Value = serde_json::from_str(raw_metadata_json)?;
    let summary = root["locales"].as_object().into_iter().flatten();
    let summary = summary
        .filter_map(|(language, texts)| {
            Some((language.clone(), texts["summary"].as_str()?.to_owned()))
        })
        .collect();
    let mut visual: PluginVisualMetadata = serde_json::from_value(root)?;
    visual.summary = summary;
    Ok(visual)
}

/// Builds a `body/discover` `_meta` object directly from an embedded `plugin-metadata.json`.
///
/// Populates `display_name`, `capability_labels` (when non-empty), `icon_svg`,
/// `assistant_scope`, and `config_schema` so runtime `body/discover` stays synchronized
/// with the static `plugin-metadata.json` manifest.
#[must_use]
pub fn discover_meta_from_plugin_metadata(raw_metadata_json: &str) -> Option<Value> {
    let root: Value = serde_json::from_str(raw_metadata_json).ok()?;
    let visual = parse_plugin_visual_metadata(raw_metadata_json).ok()?;

    let mut out = Map::new();
    if let Some(display_name) = root
        .pointer("/locales/en/display_name")
        .and_then(Value::as_str)
        .or_else(|| root.get("canonical_name").and_then(Value::as_str))
    {
        out.insert(
            "display_name".to_owned(),
            Value::String(display_name.to_owned()),
        );
    }
    if let Some(labels) = root
        .pointer("/locales/en/labels")
        .and_then(Value::as_object)
        && !labels.is_empty()
    {
        out.insert(
            "capability_labels".to_owned(),
            Value::Object(labels.clone()),
        );
    }
    insert_visual_fields(&mut out, &visual);
    Some(Value::Object(out))
}

/// Enriches an existing `discover_meta` JSON object with `icon_svg`, `assistant_scope`,
/// and `config_schema` parsed from an embedded `plugin-metadata.json`.
#[must_use]
pub fn with_visual_metadata(base_meta: Value, raw_metadata_json: &str) -> Value {
    let Ok(visual) = parse_plugin_visual_metadata(raw_metadata_json) else {
        return base_meta;
    };
    let mut out = match base_meta {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    insert_visual_fields(&mut out, &visual);
    Value::Object(out)
}

fn insert_visual_fields(out: &mut Map<String, Value>, visual: &PluginVisualMetadata) {
    if let Some(svg) = visual
        .icon_svg
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        out.insert("icon_svg".to_owned(), Value::String(svg.to_owned()));
    }
    if let Ok(scope_val) = serde_json::to_value(visual.assistant_scope) {
        out.insert("assistant_scope".to_owned(), scope_val);
    }
    if let Ok(schema_val) = serde_json::to_value(&visual.config_schema) {
        out.insert("config_schema".to_owned(), schema_val);
    }
    if !visual.summary.is_empty() {
        out.insert("summary".to_owned(), serde_json::json!(visual.summary));
    }
}

/// Re-exported metadata types for plugin callers.
pub type VisualMetadata = PluginVisualMetadata;
pub type ConfigField = PluginConfigField;
pub type Scope = AssistantScope;
