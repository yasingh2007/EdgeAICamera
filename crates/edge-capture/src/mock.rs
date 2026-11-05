use std::time::{Duration, Instant};

use async_trait::async_trait;
use edge_core::VideoFrame;

use crate::FrameSource;

/// Synthetic scene: moving blob + optional "package" block for pipeline testing.
pub struct MockCamera {
    width: u32,
    height: u32,
    frame_interval: Duration,
    last_tick: Instant,
    t: f32,
}

impl MockCamera {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        let fps = fps.max(1);
        Self {
            width,
            height,
            frame_interval: Duration::from_secs_f32(1.0 / fps as f32),
            last_tick: Instant::now(),
            t: 0.0,
        }
    }

    fn render(&mut self) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut buf = vec![30u8; w * h * 3];

        let person_x = ((self.t.sin() * 0.35 + 0.5) * self.width as f32) as i32;
        let person_y = (self.height as f32 * 0.55) as i32;
        draw_rect(&mut buf, w, h, person_x - 20, person_y - 60, 40, 120, [200, 80, 80]);

        let pkg_x = (self.width as f32 * 0.72) as i32;
        let pkg_y = (self.height as f32 * 0.78) as i32;
        draw_rect(&mut buf, w, h, pkg_x - 25, pkg_y - 15, 50, 30, [80, 140, 220]);

        self.t += 0.04;
        buf
    }
}

fn draw_rect(buf: &mut [u8], w: usize, h: usize, x: i32, y: i32, rw: i32, rh: i32, rgb: [u8; 3]) {
    for py in y..y + rh {
        for px in x..x + rw {
            if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                continue;
            }
            let idx = (py as usize * w + px as usize) * 3;
            buf[idx..idx + 3].copy_from_slice(&rgb);
        }
    }
}

#[async_trait]
impl FrameSource for MockCamera {
    async fn next_frame(&mut self) -> anyhow::Result<VideoFrame> {
        let elapsed = self.last_tick.elapsed();
        if elapsed < self.frame_interval {
            tokio::time::sleep(self.frame_interval - elapsed).await;
        }
        self.last_tick = Instant::now();
        let data = self.render();
        Ok(VideoFrame::from_rgb24(
            self.width,
            self.height,
            now_ms(),
            data,
        ))
    }
}

pub(crate) fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
