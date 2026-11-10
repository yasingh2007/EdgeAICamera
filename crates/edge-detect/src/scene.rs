use edge_core::{AlertEvent, AppConfig, FrameAnalysis, VideoFrame};

use crate::abnormal::AbnormalTracker;
use crate::fall::FallTracker;
use crate::intruder::check_intruder;
use crate::motion::MotionEstimator;
use crate::package_theft::PackageTheftTracker;

pub struct SceneEngine {
    motion: MotionEstimator,
    package: PackageTheftTracker,
    fall: FallTracker,
    abnormal: AbnormalTracker,
}

impl SceneEngine {
    pub fn new() -> Self {
        Self {
            motion: MotionEstimator::new(),
            package: PackageTheftTracker::new(),
            fall: FallTracker::new(),
            abnormal: AbnormalTracker::new(),
        }
    }

    pub fn motion_score(&mut self, frame: &VideoFrame) -> f32 {
        self.motion.score(&frame.data)
    }

    pub fn analyze_frame(
        &mut self,
        cfg: &AppConfig,
        frame: &VideoFrame,
        detections: Vec<edge_core::Detection>,
        motion_score: f32,
    ) -> (FrameAnalysis, Vec<AlertEvent>) {
        let analysis = FrameAnalysis {
            motion_score,
            detections,
        };
        let _ = frame;

        let mut alerts = Vec::new();
        if let Some(a) = check_intruder(cfg, &analysis) {
            alerts.push(a);
        }
        if let Some(a) = self.package.update(cfg, &analysis) {
            alerts.push(a);
        }
        if let Some(a) = self.fall.update(cfg, &analysis) {
            alerts.push(a);
        }
        if let Some(a) = self.abnormal.update(cfg, &analysis, self.motion.baseline()) {
            alerts.push(a);
        }
        (analysis, alerts)
    }
}

impl Default for SceneEngine {
    fn default() -> Self {
        Self::new()
    }
}
