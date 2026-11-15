use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use edge_core::{ActionsConfig, AlertEvent, AlertKind, AlertSink};
use tracing::{debug, warn};

pub struct ActionsSink {
    cfg: ActionsConfig,
    client: reqwest::Client,
}

impl ActionsSink {
    pub fn new(cfg: ActionsConfig) -> Result<Arc<Self>> {
        if !cfg.enabled {
            return Ok(Arc::new(Self {
                cfg,
                client: reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(5))
                    .build()?,
            }));
        }
        Ok(Arc::new(Self {
            cfg,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()?,
        }))
    }
}

#[async_trait]
impl AlertSink for ActionsSink {
    async fn emit(&self, event: AlertEvent, _frame: Option<&edge_core::VideoFrame>) {
        if !self.cfg.enabled {
            return;
        }
        let payload = serde_json::json!({
            "id": event.id,
            "kind": event.kind,
            "message": event.message,
            "confidence": event.confidence,
            "timestamp": event.timestamp,
            "snapshot_path": event.snapshot_path,
            "metadata": event.metadata,
        });
        let client = self.client.clone();
        let cfg = self.cfg.clone();

        tokio::spawn(async move {
            for url in &cfg.webhook_urls {
                if let Err(e) = client.post(url).json(&payload).send().await {
                    warn!(url = %url, error = %e, "webhook delivery failed");
                }
            }
            if let Some(ref ha) = cfg.homeassistant_webhook {
                let body = serde_json::json!({
                    "source": "edge-camera",
                    "alert": payload,
                });
                if let Err(e) = client.post(ha).json(&body).send().await {
                    warn!(error = %e, "home assistant webhook failed");
                }
            }
            if let Some(ref topic) = cfg.ntfy_topic {
                let url = format!(
                    "{}/{}",
                    cfg.ntfy_server.trim_end_matches('/'),
                    topic.trim_start_matches('/')
                );
                let title = kind_title(event.kind);
                if let Err(e) = client
                    .post(&url)
                    .header("Title", title)
                    .header("Tags", "warning")
                    .body(event.message.clone())
                    .send()
                    .await
                {
                    warn!(error = %e, "ntfy delivery failed");
                }
            }
            if cfg.mqtt_enabled {
                #[cfg(feature = "mqtt-actions")]
                if let Err(e) = publish_mqtt(&cfg, &payload).await {
                    warn!(error = %e, "mqtt publish failed");
                }
                #[cfg(not(feature = "mqtt-actions"))]
                warn!("mqtt_enabled but binary built without --features mqtt-actions");
            }
            debug!(id = %event.id, "alert actions dispatched");
        });
    }
}

fn kind_title(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Intruder => "Intruder",
        AlertKind::PackageTheft => "Package theft",
        AlertKind::Fall => "Fall",
        AlertKind::AbnormalActivity => "Abnormal activity",
        AlertKind::Motion => "Motion",
    }
}

#[cfg(feature = "mqtt-actions")]
async fn publish_mqtt(cfg: &ActionsConfig, payload: &serde_json::Value) -> Result<()> {
    use rumqttc::{AsyncClient, MqttOptions, QoS};
    let mut parts: Vec<&str> = cfg.mqtt_broker.split(':').collect();
    let host = parts.first().copied().unwrap_or("127.0.0.1");
    let port = parts
        .get(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(1883);
    let mut opts = MqttOptions::new("edge-camera", host, port);
    opts.set_keep_alive(std::time::Duration::from_secs(20));
    if let (Some(u), Some(p)) = (&cfg.mqtt_username, &cfg.mqtt_password) {
        opts.set_credentials(u.clone(), p.clone());
    }
    let (client, mut eventloop) = AsyncClient::new(opts, 10);
    let body = serde_json::to_string(payload)?;
    client
        .publish(&cfg.mqtt_topic, QoS::AtMostOnce, false, body)
        .await?;
    for _ in 0..20 {
        if eventloop.poll().await.is_ok() {
            break;
        }
    }
    Ok(())
}