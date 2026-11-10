use std::collections::VecDeque;
use std::path::Path;

use bytes::Bytes;
use edge_core::{encode_jpeg_rgb, PerformanceConfig, VideoFrame};
use uuid::Uuid;

struct BufferedFrame {
    jpeg: Bytes,
}

pub struct FrameRingBuffer {
    capacity: usize,
    frames: VecDeque<BufferedFrame>,
    quality: u8,
}

impl FrameRingBuffer {
    pub fn new(perf: &PerformanceConfig, camera_fps: u32) -> Self {
        Self {
            capacity: perf.ring_capacity_frames(camera_fps),
            frames: VecDeque::with_capacity(perf.ring_capacity_frames(camera_fps)),
            quality: perf.clip_jpeg_quality,
        }
    }

    pub fn push(&mut self, frame: &VideoFrame) {
        if let Ok(jpeg) = encode_jpeg_rgb(frame, self.quality) {
            self.frames.push_back(BufferedFrame { jpeg });
            while self.frames.len() > self.capacity {
                self.frames.pop_front();
            }
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

  /// Write pre-alert JPEG sequence to `clip_dir/{alert_id}/`.
    pub fn materialize_clip(&self, clip_dir: &str, alert_id: &Uuid) -> Option<String> {
        if self.frames.is_empty() {
            return None;
        }
        let dir = Path::new(clip_dir).join(alert_id.to_string());
        std::fs::create_dir_all(&dir).ok()?;
        for (i, f) in self.frames.iter().enumerate() {
            let path = dir.join(format!("{:05}.jpg", i));
            std::fs::write(path, &f.jpeg).ok()?;
        }
        Some(dir.display().to_string())
    }
}
