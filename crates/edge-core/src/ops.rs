use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsConfig {
    /// Reload zones, detectors, performance, and actions from config without restart.
    #[serde(default = "default_true")]
    pub hot_reload: bool,
    /// Watch the config file for changes (debounced).
    #[serde(default = "default_true")]
    pub watch_config: bool,
    #[serde(default = "default_debounce_ms")]
    pub reload_debounce_ms: u64,
    /// Optional shared secret for `POST /admin/reload` (empty = no check; use on trusted LAN only).
    #[serde(default)]
    pub admin_token: String,
}

fn default_true() -> bool {
    true
}

fn default_debounce_ms() -> u64 {
    500
}

impl Default for OpsConfig {
    fn default() -> Self {
        Self {
            hot_reload: default_true(),
            watch_config: default_true(),
            reload_debounce_ms: default_debounce_ms(),
            admin_token: String::new(),
        }
    }
}