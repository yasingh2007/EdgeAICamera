use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct PipelineMetrics {
    pub frames_processed: AtomicU64,
    pub inferences_run: AtomicU64,
    pub inferences_skipped: AtomicU64,
    pub inference_ms_total: AtomicU64,
    pub inference_ms_last: AtomicU64,
    pub frame_ms_total: AtomicU64,
    pub frame_ms_last: AtomicU64,
    pub ring_buffer_frames: AtomicU64,
    pub dropped_frames: AtomicU64,
    pub alerts_emitted: AtomicU64,
    pub alerts_suppressed_cooldown: AtomicU64,
    pub config_reloads: AtomicU64,
    pub last_config_reload_unix: AtomicU64,
    started: std::sync::Mutex<Option<Instant>>,
}

impl PipelineMetrics {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self {
            started: std::sync::Mutex::new(Some(Instant::now())),
            ..Default::default()
        })
    }

    pub fn record_frame(&self, duration: std::time::Duration) {
        self.frames_processed.fetch_add(1, Ordering::Relaxed);
        let ms = duration.as_millis() as u64;
        self.frame_ms_last.store(ms, Ordering::Relaxed);
        self.frame_ms_total.fetch_add(ms, Ordering::Relaxed);
    }

    pub fn record_inference(&self, duration: std::time::Duration, ran: bool) {
        if ran {
            self.inferences_run.fetch_add(1, Ordering::Relaxed);
            let ms = duration.as_millis() as u64;
            self.inference_ms_last.store(ms, Ordering::Relaxed);
            self.inference_ms_total.fetch_add(ms, Ordering::Relaxed);
        } else {
            self.inferences_skipped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn set_ring_len(&self, len: usize) {
        self.ring_buffer_frames.store(len as u64, Ordering::Relaxed);
    }

    pub fn record_alert_emitted(&self) {
        self.alerts_emitted.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_alert_suppressed(&self) {
        self.alerts_suppressed_cooldown.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_config_reload(&self) {
        self.config_reloads.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.last_config_reload_unix.store(now, Ordering::Relaxed);
    }

    pub fn to_json(&self) -> serde_json::Value {
        let processed = self.frames_processed.load(Ordering::Relaxed);
        let inferences = self.inferences_run.load(Ordering::Relaxed);
        let infer_total = self.inference_ms_total.load(Ordering::Relaxed);
        let frame_total = self.frame_ms_total.load(Ordering::Relaxed);
        let avg_infer_ms = if inferences > 0 {
            infer_total as f64 / inferences as f64
        } else {
            0.0
        };
        let avg_frame_ms = if processed > 0 {
            frame_total as f64 / processed as f64
        } else {
            0.0
        };
        let uptime_s = self
            .started
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|t| t.elapsed().as_secs_f64()))
            .unwrap_or(0.0);
        let effective_fps = if uptime_s > 0.0 {
            processed as f64 / uptime_s
        } else {
            0.0
        };
        serde_json::json!({
            "frames_processed": processed,
            "effective_fps": round2(effective_fps),
            "frame_ms_last": self.frame_ms_last.load(Ordering::Relaxed),
            "frame_ms_avg": round1(avg_frame_ms),
            "inferences_run": inferences,
            "inferences_skipped": self.inferences_skipped.load(Ordering::Relaxed),
            "inference_ms_last": self.inference_ms_last.load(Ordering::Relaxed),
            "inference_ms_avg": round1(avg_infer_ms),
            "ring_buffer_frames": self.ring_buffer_frames.load(Ordering::Relaxed),
            "dropped_frames": self.dropped_frames.load(Ordering::Relaxed),
            "alerts_emitted": self.alerts_emitted.load(Ordering::Relaxed),
            "alerts_suppressed_cooldown": self.alerts_suppressed_cooldown.load(Ordering::Relaxed),
            "config_reloads": self.config_reloads.load(Ordering::Relaxed),
            "last_config_reload_unix": self.last_config_reload_unix.load(Ordering::Relaxed),
            "uptime_seconds": round1(uptime_s),
        })
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}