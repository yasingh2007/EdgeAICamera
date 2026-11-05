#[cfg(feature = "onnx")]
mod onnx;

use edge_core::{Detection, InferenceConfig, VideoFrame};

use crate::ObjectDetector;

/// Color-blob detector aligned with `edge-capture` mock scene; also usable when no ONNX model is present.
pub struct HeuristicDetector {
    person_class: u32,
    package_classes: Vec<u32>,
    conf: f32,
}

impl HeuristicDetector {
    pub fn new(cfg: &InferenceConfig) -> Self {
        Self {
            person_class: cfg.person_class_id,
            package_classes: cfg.package_class_ids.clone(),
            conf: cfg.confidence_threshold,
        }
    }

    fn find_blob(
        frame: &VideoFrame,
        target: [u8; 3],
        tolerance: u8,
        min_pixels: usize,
    ) -> Option<[f32; 4]> {
        let w = frame.width as usize;
        let h = frame.height as usize;
        let mut min_x = w;
        let mut min_y = h;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        let mut count = 0usize;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                let px = [frame.data[i], frame.data[i + 1], frame.data[i + 2]];
                if color_match(px, target, tolerance) {
                    count += 1;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if count < min_pixels {
            return None;
        }
        let fw = frame.width as f32;
        let fh = frame.height as f32;
        Some([
            min_x as f32 / fw,
            min_y as f32 / fh,
            (max_x - min_x) as f32 / fw,
            (max_y - min_y) as f32 / fh,
        ])
    }
}

fn color_match(px: [u8; 3], target: [u8; 3], tol: u8) -> bool {
    px.iter()
        .zip(target)
        .all(|(a, b)| a.abs_diff(b) <= tol)
}

impl ObjectDetector for HeuristicDetector {
    fn detect(&mut self, frame: &VideoFrame) -> anyhow::Result<Vec<Detection>> {
        let mut out = Vec::new();
        if let Some(bbox) = Self::find_blob(frame, [200, 80, 80], 40, 200) {
            out.push(Detection {
                class_id: self.person_class,
                label: "person".into(),
                confidence: self.conf.max(0.7),
                bbox,
            });
        }
        if let Some(bbox) = Self::find_blob(frame, [80, 140, 220], 40, 80) {
            let class_id = self.package_classes.first().copied().unwrap_or(26);
            out.push(Detection {
                class_id,
                label: "suitcase".into(),
                confidence: self.conf.max(0.65),
                bbox,
            });
        }
        Ok(out)
    }
}

#[cfg(feature = "onnx")]
pub use onnx::OnnxYoloDetector;