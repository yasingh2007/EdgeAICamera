use std::time::{Duration, Instant};

use edge_core::{bbox_center, norm_distance, AlertEvent, AlertKind, AppConfig, Detection, FrameAnalysis, iou};

#[derive(Debug)]
struct TrackedPackage {
    bbox: [f32; 4],
    settled_at: Instant,
    last_seen: Instant,
    person_nearby_at: Option<Instant>,
}

pub struct PackageTheftTracker {
    packages: Vec<TrackedPackage>,
}

impl PackageTheftTracker {
    pub fn new() -> Self {
        Self {
            packages: Vec::new(),
        }
    }

    pub fn update(&mut self, cfg: &AppConfig, analysis: &FrameAnalysis) -> Option<AlertEvent> {
        if !cfg.detectors.package_theft.enabled {
            return None;
        }
        let now = Instant::now();
        let settle = Duration::from_secs_f32(cfg.detectors.package_theft.settle_seconds);
        let theft_window = Duration::from_secs_f32(cfg.detectors.package_theft.theft_window_seconds);
        let prox = cfg.detectors.package_theft.person_proximity_norm;

        let package_dets: Vec<&Detection> = analysis
            .detections
            .iter()
            .filter(|d| cfg.inference.package_class_ids.contains(&d.class_id))
            .collect();

        let people: Vec<&Detection> = analysis
            .detections
            .iter()
            .filter(|d| d.class_id == cfg.inference.person_class_id)
            .collect();

        for pkg in package_dets {
            if let Some(track) = self
                .packages
                .iter_mut()
                .find(|t| iou(t.bbox, pkg.bbox) > 0.3)
            {
                track.bbox = pkg.bbox;
                track.last_seen = now;
            } else {
                self.packages.push(TrackedPackage {
                    bbox: pkg.bbox,
                    settled_at: now,
                    last_seen: now,
                    person_nearby_at: None,
                });
            }
        }

        for track in &mut self.packages {
            let pc = bbox_center(track.bbox);
            for person in &people {
                let dist = norm_distance(pc, bbox_center(person.bbox));
                if dist <= prox {
                    track.person_nearby_at = Some(now);
                }
            }
        }

        let mut alert = None;
        self.packages.retain(|track| {
            let missing = now.duration_since(track.last_seen) > Duration::from_secs(2);
            if missing
                && now.duration_since(track.settled_at) >= settle
                && track
                    .person_nearby_at
                    .map(|t| now.duration_since(t) <= theft_window)
                    .unwrap_or(false)
            {
                alert = Some(
                    AlertEvent::new(
                        AlertKind::PackageTheft,
                        "Tracked package disappeared after person interaction",
                        0.75,
                    )
                    .with_metadata(serde_json::json!({ "last_bbox": track.bbox })),
                );
                return false;
            }
            !missing || now.duration_since(track.settled_at) < settle
        });
        alert
    }
}

impl Default for PackageTheftTracker {
    fn default() -> Self {
        Self::new()
    }
}
