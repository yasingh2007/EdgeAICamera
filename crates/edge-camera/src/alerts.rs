use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use async_trait::async_trait;
use edge_core::{ActionsConfig, AlertEvent, AlertSink, AlertsConfig, VideoFrame};

use crate::actions_sink::ActionsSink;
use tokio::sync::RwLock;
use tracing::info;
use uuid::Uuid;

pub struct CompositeSink {
    inner: Vec<Arc<dyn AlertSink>>,
}

impl CompositeSink {
    pub fn new(
        cfg: &AlertsConfig,
        actions: &ActionsConfig,
        recent: Arc<RwLock<Vec<AlertEvent>>>,
    ) -> Result<Self> {
        let mut inner: Vec<Arc<dyn AlertSink>> = vec![
            Arc::new(FileLogSink {
                path: cfg.event_log_path.clone(),
            }),
            Arc::new(RecentEventsSink { recent }),
        ];
        let action_sink = ActionsSink::new(actions.clone())?;
        inner.push(action_sink);
        Ok(Self { inner })
    }
}

#[async_trait]
impl AlertSink for CompositeSink {
    async fn emit(&self, event: AlertEvent, frame: Option<&VideoFrame>) {
        for s in &self.inner {
            s.emit(event.clone(), frame).await;
        }
    }
}

struct FileLogSink {
    path: String,
}

#[async_trait]
impl AlertSink for FileLogSink {
    async fn emit(&self, event: AlertEvent, _frame: Option<&VideoFrame>) {
        let line = match serde_json::to_string(&event) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!(error = %e, "serialize alert");
                return;
            }
        };
        if let Err(e) = append_line(&self.path, &line) {
            tracing::error!(error = %e, "write alert log");
        }
        info!(kind = ?event.kind, message = %event.message, "alert");
    }
}

struct RecentEventsSink {
    recent: Arc<RwLock<Vec<AlertEvent>>>,
}

#[async_trait]
impl AlertSink for RecentEventsSink {
    async fn emit(&self, event: AlertEvent, _frame: Option<&VideoFrame>) {
        let mut guard = self.recent.write().await;
        guard.push(event);
        if guard.len() > 200 {
            let drain = guard.len() - 200;
            guard.drain(0..drain);
        }
    }
}

fn append_line(path: &str, line: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open log {}", path))?;
    writeln!(file, "{line}")?;
    Ok(())
}

pub fn save_snapshot(dir: &str, id: &Uuid, jpeg: &bytes::Bytes) -> String {
    let path = Path::new(dir).join(format!("{id}.jpg"));
    if let Ok(mut f) = File::create(&path) {
        let _ = f.write_all(jpeg);
    }
    path.display().to_string()
}
