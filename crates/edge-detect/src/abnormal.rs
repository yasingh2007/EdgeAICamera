use std::time::{Duration, Instant};

use edge_core::{detection_in_zone, AlertEvent, AlertKind, AppConfig, FrameAnalysis};

pub struct AbnormalTracker {
    person_in_zone_since: Option<Instant>,
}

impl AbnormalTracker {
    pub fn new() -> Self {
        Self {
            person_in_zone_since: None,
        }
    }

    pub fn update(
        &mut self,
        cfg: &AppConfig,
        analysis: &FrameAnalysis,
        motion_baseline: f32,
    ) -> Option<AlertEvent> {
        if !cfg.detectors.abnormal.enabled {
            return None;
        }
        let zone = &cfg.zones.intruder_polygon;
        let loiter_limit = Duration::from_secs_f32(cfg.detectors.abnormal.loiter_seconds);
        let spike_threshold =
            motion_baseline * cfg.detectors.abnormal.motion_spike_multiplier;

        let person = analysis.detections.iter().find(|d| {
            d.class_id == cfg.inference.person_class_id && detection_in_zone(d, zone)
        });

        match person {
            Some(p) => {
                let start = self.person_in_zone_since.get_or_insert_with(Instant::now);
                if start.elapsed() >= loiter_limit {
                    self.person_in_zone_since = None;
                    return Some(AlertEvent::new(
                        AlertKind::AbnormalActivity,
                        "Loitering detected in monitored zone",
                        p.confidence,
                    ));
                }
            }
            None => self.person_in_zone_since = None,
        }

        if analysis.motion_score > spike_threshold && analysis.motion_score > motion_baseline + 5.0 {
            return Some(AlertEvent::new(
                AlertKind::AbnormalActivity,
                "Abnormal motion spike vs rolling baseline",
                (analysis.motion_score / spike_threshold).min(1.0),
            ));
        }
        None
    }
}

impl Default for AbnormalTracker {
    fn default() -> Self {
        Self::new()
    }
}
