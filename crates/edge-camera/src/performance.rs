use std::time::{Duration, Instant};

use edge_core::{Detection, PerformanceConfig};

pub struct InferenceScheduler {
    frame_index: u64,
    cached: Vec<Detection>,
}

impl InferenceScheduler {
    pub fn new() -> Self {
        Self {
            frame_index: 0,
            cached: Vec::new(),
        }
    }

    pub fn should_run_inference(&mut self, perf: &PerformanceConfig, motion_score: f32) -> bool {
        let n = perf.inference_every_n_frames.max(1);
        let periodic = self.frame_index % n as u64 == 0;
        self.frame_index += 1;
        let motion_burst =
            perf.adaptive_inference && motion_score >= perf.high_motion_threshold;
        periodic || motion_burst
    }

    pub fn detections<F>(
        &mut self,
        run: bool,
        mut infer: F,
    ) -> anyhow::Result<(Vec<Detection>, bool)>
    where
        F: FnMut() -> anyhow::Result<Vec<Detection>>,
    {
        if run {
            let d = infer()?;
            self.cached = d.clone();
            Ok((d, true))
        } else {
            Ok((self.cached.clone(), false))
        }
    }

}

pub struct FpsLimiter {
    min_interval: Option<Duration>,
    last_tick: Instant,
}

impl FpsLimiter {
    pub fn new(max_fps: u32) -> Self {
        Self {
            min_interval: Self::interval_for(max_fps),
            last_tick: Instant::now(),
        }
    }

    pub fn set_max_fps(&mut self, max_fps: u32) {
        self.min_interval = Self::interval_for(max_fps);
    }

    fn interval_for(max_fps: u32) -> Option<Duration> {
        if max_fps > 0 {
            Some(Duration::from_secs_f32(1.0 / max_fps as f32))
        } else {
            None
        }
    }

    pub async fn pace(&mut self) {
        let Some(interval) = self.min_interval else {
            return;
        };
        let elapsed = self.last_tick.elapsed();
        if elapsed < interval {
            tokio::time::sleep(interval - elapsed).await;
        }
        self.last_tick = Instant::now();
    }
}
