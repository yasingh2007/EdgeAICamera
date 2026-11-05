use edge_core::{bbox_aspect_ratio, AlertEvent, AlertKind, AppConfig, FrameAnalysis};

pub struct FallTracker {
    saw_upright: bool,
    fallen_frames: u32,
}

impl FallTracker {
    pub fn new() -> Self {
        Self {
            saw_upright: false,
            fallen_frames: 0,
        }
    }

    pub fn update(&mut self, cfg: &AppConfig, analysis: &FrameAnalysis) -> Option<AlertEvent> {
        if !cfg.detectors.fall.enabled {
            return None;
        }
        let person = analysis.detections.iter().find(|d| {
            d.class_id == cfg.inference.person_class_id
        });
        let Some(person) = person else {
            self.fallen_frames = 0;
            return None;
        };
        let aspect = bbox_aspect_ratio(person.bbox);
        if aspect <= cfg.detectors.fall.upright_aspect_max {
            self.saw_upright = true;
        }
        if self.saw_upright && aspect >= cfg.detectors.fall.fallen_aspect_min {
            self.fallen_frames = self.fallen_frames.saturating_add(1);
        } else if aspect < cfg.detectors.fall.fallen_aspect_min {
            self.fallen_frames = 0;
        }
        if self.fallen_frames >= cfg.detectors.fall.confirm_frames {
            self.fallen_frames = 0;
            return Some(
                AlertEvent::new(
                    AlertKind::Fall,
                    "Possible fall: person bounding box shifted to horizontal posture",
                    person.confidence,
                )
                .with_metadata(serde_json::json!({ "aspect": aspect, "bbox": person.bbox })),
            );
        }
        None
    }
}

impl Default for FallTracker {
    fn default() -> Self {
        Self::new()
    }
}
