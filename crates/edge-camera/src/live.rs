use bytes::Bytes;
use edge_core::Detection;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

#[derive(Clone, Default)]
pub struct LiveFrame {
    pub jpeg: Bytes,
    pub detections: Vec<Detection>,
    pub motion_score: f32,
    pub timestamp_ms: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LiveFrameMeta {
    pub detections: Vec<Detection>,
    pub motion_score: f32,
    pub timestamp_ms: u64,
    pub zone: Vec<[f32; 2]>,
}

pub fn live_channel() -> (watch::Sender<LiveFrame>, watch::Receiver<LiveFrame>) {
    watch::channel(LiveFrame::default())
}

impl LiveFrame {
    pub fn meta_json(&self, zone: &[[f32; 2]]) -> LiveFrameMeta {
        LiveFrameMeta {
            detections: self.detections.clone(),
            motion_score: self.motion_score,
            timestamp_ms: self.timestamp_ms,
            zone: zone.to_vec(),
        }
    }
}