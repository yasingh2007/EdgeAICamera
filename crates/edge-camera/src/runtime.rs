use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use edge_core::{ActionsConfig, AppConfig};
use tokio::sync::RwLock;
use tracing::info;

use crate::metrics::PipelineMetrics;

/// Hot-reloadable application settings (camera device and ONNX path require restart).
#[derive(Clone)]
pub struct RuntimeHandle {
    pub config: Arc<RwLock<AppConfig>>,
    pub actions: Arc<RwLock<ActionsConfig>>,
    pub zones: Arc<RwLock<Vec<[f32; 2]>>>,
    pub path: PathBuf,
    pub metrics: Arc<PipelineMetrics>,
}

impl RuntimeHandle {
    pub fn new(cfg: AppConfig, path: PathBuf, metrics: Arc<PipelineMetrics>) -> Self {
        let zones = cfg.zones.intruder_polygon.clone();
        let actions = cfg.actions.clone();
        Self {
            config: Arc::new(RwLock::new(cfg)),
            actions: Arc::new(RwLock::new(actions)),
            zones: Arc::new(RwLock::new(zones)),
            path,
            metrics,
        }
    }

    pub async fn snapshot_config(&self) -> AppConfig {
        let mut cfg = self.config.read().await.clone();
        cfg.zones.intruder_polygon = self.zones.read().await.clone();
        cfg.actions = self.actions.read().await.clone();
        cfg
    }

    pub async fn reload_from_disk(&self) -> Result<()> {
        let new_cfg = AppConfig::load(&self.path)?;
        self.apply_config(new_cfg).await
    }

    pub async fn apply_config(&self, new_cfg: AppConfig) -> Result<()> {
        {
            let mut actions = self.actions.write().await;
            *actions = new_cfg.actions.clone();
        }
        {
            let mut zones = self.zones.write().await;
            *zones = new_cfg.zones.intruder_polygon.clone();
        }
        {
            let mut cfg = self.config.write().await;
            // Camera, ONNX model, and HTTP bind address require process restart.
            let mut merged = new_cfg;
            let prev = cfg.clone();
            merged.camera = prev.camera;
            merged.inference = prev.inference;
            merged.alerts.listen_addr = prev.alerts.listen_addr;
            *cfg = merged;
        }
        self.metrics.record_config_reload();
        info!(path = %self.path.display(), "config hot-reloaded");
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}