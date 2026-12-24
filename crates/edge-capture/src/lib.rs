mod mock;
mod source;

#[cfg(all(target_os = "linux", feature = "v4l2"))]
mod v4l2;

#[cfg(feature = "mock")]
pub use mock::MockCamera;
pub use source::*;

use anyhow::Result;
use edge_core::CameraConfig;

pub fn open_camera(cfg: &CameraConfig) -> Result<Box<dyn FrameSource>> {
    #[cfg(all(target_os = "linux", feature = "v4l2"))]
    {
        if let Ok(cam) = v4l2::V4l2Camera::open(cfg) {
            tracing::info!(device = %cfg.device, "opened V4L2 camera");
            return Ok(Box::new(cam));
        }
        tracing::warn!("V4L2 open failed, trying fallback");
    }

    #[cfg(all(target_os = "linux", feature = "jetson-gst"))]
    {
        if let Ok(cam) = jetson_gst::GstCamera::open(cfg) {
            return Ok(Box::new(cam));
        }
    }

    #[cfg(feature = "mock")]
    {
        tracing::info!("using mock camera source");
        return Ok(Box::new(mock::MockCamera::new(cfg.width, cfg.height, cfg.fps)));
    }

    #[cfg(not(feature = "mock"))]
    Err(anyhow::anyhow!(
        "no camera backend available; rebuild with --features mock or v4l2"
    ))
}

#[cfg(all(target_os = "linux", feature = "jetson-gst"))]
mod jetson_gst {
    use anyhow::{Context, Result};
    use edge_core::{CameraConfig, VideoFrame};
    use std::process::{Command, Stdio};
    use std::io::Read;
    use std::sync::{Arc, Mutex};

    use super::FrameSource;

    pub struct GstCamera {
        width: u32,
        height: u32,
        child: Mutex<std::process::Child>,
    }

    impl GstCamera {
        pub fn open(cfg: &CameraConfig) -> Result<Self> {
            let pipeline = std::env::var("EDGE_CAMERA_GST_PIPELINE").unwrap_or_else(|_| {
                format!(
                    "v4l2src device={} ! video/x-raw,width={},height={},framerate={}/1 ! videoconvert ! video/x-raw,format=RGB ! fdsink fd=1",
                    cfg.device, cfg.width, cfg.height, cfg.fps
                )
            });
            let mut child = Command::new("gst-launch-1.0")
                .args(["-q", "-e"])
                .arg(&pipeline)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .context("spawn gst-launch-1.0; set EDGE_CAMERA_GST_PIPELINE for CSI cameras")?;
            Ok(Self {
                width: cfg.width,
                height: cfg.height,
                child: Mutex::new(child),
            })
        }
    }

    #[async_trait::async_trait]
    impl FrameSource for GstCamera {
        async fn next_frame(&mut self) -> Result<VideoFrame> {
            let len = (self.width * self.height * 3) as usize;
            let mut buf = vec![0u8; len];
            let mut child = self.child.lock().unwrap();
            let stdout = child.stdout.as_mut().context("gst stdout")?;
            stdout.read_exact(&mut buf)?;
            Ok(VideoFrame::from_rgb24(
                self.width,
                self.height,
                now_ms(),
                buf,
            ))
        }
    }

    fn now_ms() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}
