use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    /// Run object detector every N frames (1 = every frame). Motion always runs each frame.
    #[serde(default = "default_inference_every_n")]
    pub inference_every_n_frames: u32,
    /// When true, also run inference on any frame with motion above `high_motion_threshold`.
    #[serde(default = "default_true")]
    pub adaptive_inference: bool,
    #[serde(default = "default_motion_threshold")]
    pub high_motion_threshold: f32,
    /// Cap pipeline processing rate (0 = no cap). Useful on Pi to limit CPU heat.
    #[serde(default)]
    pub max_process_fps: u32,
    #[serde(default = "default_true")]
    pub ring_buffer_enabled: bool,
    #[serde(default = "default_ring_seconds")]
    pub ring_buffer_seconds: f32,
    #[serde(default = "default_clip_dir")]
    pub clip_dir: String,
    #[serde(default = "default_clip_quality")]
    pub clip_jpeg_quality: u8,
}

fn default_inference_every_n() -> u32 {
    3
}

fn default_true() -> bool {
    true
}

fn default_motion_threshold() -> f32 {
    10.0
}

fn default_ring_seconds() -> f32 {
    10.0
}

fn default_clip_dir() -> String {
    "data/clips".into()
}

fn default_clip_quality() -> u8 {
    70
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            inference_every_n_frames: default_inference_every_n(),
            adaptive_inference: default_true(),
            high_motion_threshold: default_motion_threshold(),
            max_process_fps: 0,
            ring_buffer_enabled: default_true(),
            ring_buffer_seconds: default_ring_seconds(),
            clip_dir: default_clip_dir(),
            clip_jpeg_quality: default_clip_quality(),
        }
    }
}

impl PerformanceConfig {
    pub fn ring_capacity_frames(&self, camera_fps: u32) -> usize {
        let fps = camera_fps.max(1) as f32;
        let secs = self.ring_buffer_seconds.max(1.0);
        (fps * secs).ceil() as usize
    }
}
