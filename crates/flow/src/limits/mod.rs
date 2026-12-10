//! Limits: the longest one run of an agent may take (`limit.time`) and the most tokens a task may use
//! (`limit.tokens`), and the provider's own usage limit (usage.rs, usage_tick.rs, quota_told.rs). One area per file. In plain words:
//! docs/limits.md and docs/system-banner.md.
pub mod budget;
pub mod quota_told;
pub mod reached;
pub mod run;
pub mod shown;
pub mod spent;
pub mod tick;
pub mod usage;
pub mod usage_tick;
