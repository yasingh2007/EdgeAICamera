use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub camera: CameraConfig,
    pub inference: InferenceConfig,
    pub zones: ZonesConfig,
    pub detectors: DetectorsConfig,
    pub alerts: AlertsConfig,
    #[serde(default)]
    pub schedule: ScheduleConfig,
    #[serde(default)]
    pub performance: crate::PerformanceConfig,
    #[serde(default)]
    pub actions: crate::ActionsConfig,
    #[serde(default)]
    pub ops: crate::OpsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraConfig {
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// `auto` tries MJPEG then RGB24 (lower USB bandwidth on Pi). `mjpeg` | `rgb24`.
    #[serde(default = "default_pixel_format")]
    pub pixel_format: String,
}

fn default_pixel_format() -> String {
    "auto".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceConfig {
    pub model_path: String,
    pub input_width: u32,
    pub input_height: u32,
    pub confidence_threshold: f32,
    pub person_class_id: u32,
    #[serde(default = "default_package_classes")]
    pub package_class_ids: Vec<u32>,
    /// Ordered list: `tensorrt`, `cuda`, `cpu`, `coreml` (ORT must be built with matching feature).
    #[serde(default)]
    pub execution_providers: Vec<String>,
    #[serde(default)]
    pub tensorrt_fp16: bool,
    #[serde(default)]
    pub tensorrt_int8: bool,
    #[serde(default)]
    pub tensorrt_engine_cache_path: Option<String>,
}

fn default_package_classes() -> Vec<u32> {
    vec![24, 26, 28]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZonesConfig {
    #[serde(default)]
    pub intruder_polygon: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectorsConfig {
    pub intruder: IntruderDetectorConfig,
    pub package_theft: PackageTheftConfig,
    pub fall: FallDetectorConfig,
    pub abnormal: AbnormalDetectorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntruderDetectorConfig {
    pub enabled: bool,
    pub min_confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageTheftConfig {
    pub enabled: bool,
    pub settle_seconds: f32,
    pub theft_window_seconds: f32,
    pub person_proximity_norm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallDetectorConfig {
    pub enabled: bool,
    pub upright_aspect_max: f32,
    pub fallen_aspect_min: f32,
    pub confirm_frames: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbnormalDetectorConfig {
    pub enabled: bool,
    pub loiter_seconds: f32,
    pub motion_spike_multiplier: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertsConfig {
    pub listen_addr: String,
    pub event_log_path: String,
    pub snapshot_dir: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_quiet_start")]
    pub quiet_start: String,
    #[serde(default = "default_quiet_end")]
    pub quiet_end: String,
}

fn default_quiet_start() -> String {
    "23:00".into()
}

fn default_quiet_end() -> String {
    "06:00".into()
}

impl AppConfig {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let text = std::fs::read_to_string(path.as_ref())
            .with_context(|| format!("read config {}", path.as_ref().display()))?;
        let cfg: AppConfig = toml::from_str(&text).context("parse config TOML")?;
        Ok(cfg)
    }

    pub fn save_intruder_polygon(path: impl AsRef<Path>, polygon: &[[f32; 2]]) -> Result<()> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("read {}", path.display()))?;
        let mut root: toml::Value =
            toml::from_str(&text).context("parse config for zone update")?;
        let arr: Vec<toml::Value> = polygon
            .iter()
            .map(|[x, y]| {
                toml::Value::Array(vec![
                    toml::Value::from(*x as f64),
                    toml::Value::from(*y as f64),
                ])
            })
            .collect();
        root["zones"]["intruder_polygon"] = toml::Value::Array(arr);
        std::fs::write(
            path,
            toml::to_string_pretty(&root).context("serialize config")?,
        )
        .with_context(|| format!("write {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_example_config() {
        let root = env!("CARGO_MANIFEST_DIR");
        let path = format!("{root}/../../config.example.toml");
        let cfg = AppConfig::load(&path).expect("example config");
        assert_eq!(cfg.camera.width, 640);
        assert!(cfg.detectors.intruder.enabled);
    }
}
