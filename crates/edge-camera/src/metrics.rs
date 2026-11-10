use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Default)]
pub struct PipelineMetrics {
    pub frames_processed: AtomicU64,
    pub inferences_run: AtomicU64,
    pub inferences_skipped: AtomicU64,
    pub inference_ms_total: AtomicU64,
    pub inference_ms_last: AtomicU64,
    pub ring_buffer_frames: AtomicU64,
    pub dropped_frames: AtomicU64,
    started: std::sync::Mutex<Option<Instant>>,
}

impl PipelineMetrics {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self {
            started: std::sync::Mutex::new(Some(Instant::now())),
            ..Default::default()
        })
    }

    pub fn record_frame(&self) {
        self.frames_processed.fetch_add(1, Ordering::Relaxed);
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

    pub fn to_json(&self) -> serde_json::Value {
        let processed = self.frames_processed.load(Ordering::Relaxed);
        let inferences = self.inferences_run.load(Ordering::Relaxed);
        let infer_total = self.inference_ms_total.load(Ordering::Relaxed);
        let avg_infer_ms = if inferences > 0 {
            infer_total as f64 / inferences as f64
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
            "effective_fps": (effective_fps * 100.0).round() / 100.0,
            "inferences_run": inferences,
            "inferences_skipped": self.inferences_skipped.load(Ordering::Relaxed),
            "inference_ms_last": self.inference_ms_last.load(Ordering::Relaxed),
            "inference_ms_avg": (avg_infer_ms * 10.0).round() / 10.0,
            "ring_buffer_frames": self.ring_buffer_frames.load(Ordering::Relaxed),
            "dropped_frames": self.dropped_frames.load(Ordering::Relaxed),
            "uptime_seconds": (uptime_s * 10.0).round() / 10.0,
        })
    }
}
