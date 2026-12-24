//! Plugin visual and declarative configuration metadata contracts (`plugin-metadata.json` schema v2).
//!
//! All types derive/support `#[serde(default)]` so `schema: 1` manifests without `icon_svg`,
//! `assistant_scope`, or `config_schema` deserialize cleanly into safe defaults.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::waist2::MetaValue;

/// Maximum allowed size (`4 KiB`) for an inline plugin `icon_svg`.
pub const MAX_ICON_SVG_BYTES: usize = 4096;

/// Scope determining whether a plugin applies across all assistants or per assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AssistantScope {
    /// Plugin is shared across all assistants (e.g. `workspace`, `web-search`).
    #[default]
    AllAssistants,
    /// Plugin is configured/paired per assistant (e.g. `whatsapp`, `telegram`).
    PerAssistant,
}

fn default_field_type() -> String {
    "string".to_owned()
}

/// Declarative descriptor for a single configurable field in a plugin's `config_schema`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PluginConfigField {
    /// Canonical configuration key (TOML key, dotted section key, or env var name).
    pub key: String,
    /// Field input type (`"string"`, `"boolean"`, `"number"`, `"select"`, `"secret"`, `"string_list"`).
    #[serde(rename = "type", default = "default_field_type")]
    pub field_type: String,
    /// Localized field labels keyed by BCP-47/locale code (e.g. `"en"`, `"id"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub label: BTreeMap<String, String>,
    /// Localized field descriptions keyed by locale code.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub description: BTreeMap<String, String>,
    /// Optional default value for the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<MetaValue>,
    /// Whether this field is required before the plugin can operate.
    #[serde(default)]
    pub required: bool,
    /// Whether the field holds a secret (API key, bot token) that must be masked in UIs.
    #[serde(default)]
    pub secret: bool,
    /// Allowed choices when `field_type == "select"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

impl Default for PluginConfigField {
    fn default() -> Self {
        Self {
            key: String::new(),
            field_type: default_field_type(),
            label: BTreeMap::new(),
            description: BTreeMap::new(),
            default: None,
            required: false,
            secret: false,
            options: None,
        }
    }
}

/// Visual, scoping, and declarative configuration metadata for a plugin (`schema: 2`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PluginVisualMetadata {
    /// Self-contained inline `<svg ...>...</svg>` icon (`<= 4 KiB`, no `<script>` or event handlers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_svg: Option<String>,
    /// Assistant attachment scope (`"all_assistants"` or `"per_assistant"`).
    #[serde(default)]
    pub assistant_scope: AssistantScope,
    /// Declarative typed config fields representing the plugin's real configuration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_schema: Vec<PluginConfigField>,
    /// One sentence for the owner on what the plugin is for, by language.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summary: BTreeMap<String, String>,
}
