use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Intruder,
    PackageTheft,
    Fall,
    AbnormalActivity,
    Motion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEvent {
    pub id: Uuid,
    pub kind: AlertKind,
    pub timestamp: DateTime<Utc>,
    pub message: String,
    pub confidence: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_path: Option<String>,
    #[serde(default)]
    pub metadata: serde_json::Value,
}

impl AlertEvent {
    pub fn new(kind: AlertKind, message: impl Into<String>, confidence: f32) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            timestamp: Utc::now(),
            message: message.into(),
            confidence,
            snapshot_path: None,
            metadata: serde_json::Value::Null,
        }
    }

    pub fn with_snapshot(mut self, path: impl Into<String>) -> Self {
        self.snapshot_path = Some(path.into());
        self
    }

    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = metadata;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detection {
    pub class_id: u32,
    pub label: String,
    pub confidence: f32,
    /// Normalized bbox: x, y, width, height in 0..1
    pub bbox: [f32; 4],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrameAnalysis {
    pub motion_score: f32,
    pub detections: Vec<Detection>,
}
