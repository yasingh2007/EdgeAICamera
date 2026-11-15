use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionsConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub webhook_urls: Vec<String>,
    /// Home Assistant incoming webhook URL (`/api/webhook/...`).
    #[serde(default)]
    pub homeassistant_webhook: Option<String>,
    #[serde(default = "default_ntfy_server")]
    pub ntfy_server: String,
    #[serde(default)]
    pub ntfy_topic: Option<String>,
    #[serde(default)]
    pub mqtt_enabled: bool,
    #[serde(default = "default_mqtt_broker")]
    pub mqtt_broker: String,
    #[serde(default = "default_mqtt_topic")]
    pub mqtt_topic: String,
    #[serde(default)]
    pub mqtt_username: Option<String>,
    #[serde(default)]
    pub mqtt_password: Option<String>,
}

fn default_ntfy_server() -> String {
    "http://127.0.0.1:2586".into()
}

fn default_mqtt_broker() -> String {
    "127.0.0.1:1883".into()
}

fn default_mqtt_topic() -> String {
    "edge-camera/alerts".into()
}