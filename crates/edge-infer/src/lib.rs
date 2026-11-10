mod heuristic;
#[cfg(feature = "onnx")]
mod onnx;
#[cfg(feature = "onnx")]
mod session;

pub use heuristic::*;
#[cfg(feature = "onnx")]
pub use onnx::OnnxYoloDetector;

use anyhow::Result;
use edge_core::{Detection, FrameAnalysis, InferenceConfig, VideoFrame};

pub trait ObjectDetector: Send + Sync {
    fn detect(&mut self, frame: &VideoFrame) -> Result<Vec<Detection>>;
}

pub fn build_detector(cfg: &InferenceConfig) -> Result<Box<dyn ObjectDetector>> {
    #[cfg(feature = "onnx")]
    {
        if std::path::Path::new(&cfg.model_path).exists() {
            tracing::info!(path = %cfg.model_path, "loading ONNX detector");
            return Ok(Box::new(OnnxYoloDetector::new(cfg)?));
        }
        tracing::warn!(
            path = %cfg.model_path,
            "ONNX model missing; using heuristic detector (dev only)"
        );
    }
    Ok(Box::new(heuristic::HeuristicDetector::new(cfg)))
}

pub fn merge_analysis(
    motion_score: f32,
    detections: Vec<Detection>,
) -> FrameAnalysis {
    FrameAnalysis {
        motion_score,
        detections,
    }
}
