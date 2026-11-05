use edge_core::{detection_in_zone, AlertEvent, AlertKind, AppConfig, FrameAnalysis};

pub fn check_intruder(cfg: &AppConfig, analysis: &FrameAnalysis) -> Option<AlertEvent> {
    if !cfg.detectors.intruder.enabled {
        return None;
    }
    let zone = &cfg.zones.intruder_polygon;
    for det in &analysis.detections {
        if det.class_id != cfg.inference.person_class_id {
            continue;
        }
        if det.confidence < cfg.detectors.intruder.min_confidence {
            continue;
        }
        if !detection_in_zone(det, zone) {
            continue;
        }
        return Some(
            AlertEvent::new(
                AlertKind::Intruder,
                format!(
                    "Person detected in monitored zone ({:.0}% confidence)",
                    det.confidence * 100.0
                ),
                det.confidence,
            )
            .with_metadata(serde_json::json!({ "bbox": det.bbox })),
        );
    }
    None
}
