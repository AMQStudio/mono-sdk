//! Shared Waist-2 (`monoharness.body.v1`) body runtime, honest `R-47` cue tracker,
//! and split-bubble chat delivery with mid-stream barge-in and `R-09` echo correlation.

#![forbid(unsafe_code)]

pub mod cues;
pub mod metadata;
pub mod runtime;
pub mod split_bubble;

pub use cues::{
    DEFAULT_D_ART_MS, DEFAULT_PROGRESS_NOTE_MS, DEFAULT_WORKING_CUE_MS, EmittedCue, HonestCueKind,
    HonestCueThresholds, HonestCueTracker,
};
pub use metadata::{
    discover_meta_from_plugin_metadata, parse_plugin_visual_metadata, validate_icon_svg,
    with_visual_metadata,
};
pub use monoharness_protocol::{AssistantScope, PluginConfigField, PluginVisualMetadata};
pub use runtime::{
    IDEMPOTENCY_CACHE_MAX_ENTRIES, IDEMPOTENCY_CACHE_TTL_MS, PersistentBodyRuntime,
    capability_schema_hash, load_state_dir_from_env, make_refused_receipt, make_terminal_receipt,
};
pub use split_bubble::{
    BargeInToken, BubbleSender, EchoRecord, EchoRegistry, SplitBubbleOutcome, SplitError,
    deliver_split_bubbles, split_text_chunks,
};
