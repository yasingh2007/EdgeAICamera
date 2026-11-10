mod alerts;
mod metrics;
mod performance;
mod ring_buffer;
mod server;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use clap::Parser;
use edge_capture::{open_camera, FrameSource};
use edge_core::{encode_jpeg_rgb, AlertKind, AppConfig};
use edge_detect::SceneEngine;
use edge_infer::build_detector;
use metrics::PipelineMetrics;
use performance::{FpsLimiter, InferenceScheduler};
use ring_buffer::FrameRingBuffer;
use tokio::sync::RwLock;
use tracing::{info, warn};

#[derive(Parser, Debug)]
#[command(name = "edge-camera", about = "Local edge AI security camera (no cloud)")]
struct Cli {
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,

    #[arg(long, default_value_t = 0, help = "Stop after N frames (0 = run forever)")]
    max_frames: u64,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "edge_camera=info,edge_capture=info".into()),
        )
        .init();

    let cli = Cli::parse();
    let cfg = AppConfig::load(&cli.config)
        .with_context(|| format!("load {}", cli.config.display()))?;
    std::fs::create_dir_all("data").ok();
    std::fs::create_dir_all(&cfg.alerts.snapshot_dir).ok();
    if cfg.performance.ring_buffer_enabled {
        std::fs::create_dir_all(&cfg.performance.clip_dir).ok();
    }

    let metrics = PipelineMetrics::shared();
    let recent_events: Arc<RwLock<Vec<edge_core::AlertEvent>>> =
        Arc::new(RwLock::new(Vec::new()));
    let sink = Arc::new(alerts::CompositeSink::new(&cfg.alerts, recent_events.clone())?);
    server::spawn(
        cfg.alerts.listen_addr.clone(),
        recent_events.clone(),
        metrics.clone(),
    );

    let mut camera = open_camera(&cfg.camera)?;
    let mut detector = build_detector(&cfg.inference)?;
    let mut scene = SceneEngine::new();
    let mut scheduler = InferenceScheduler::new();
    let mut ring = if cfg.performance.ring_buffer_enabled {
        Some(FrameRingBuffer::new(
            &cfg.performance,
            cfg.camera.fps,
        ))
    } else {
        None
    };
    let mut limiter = FpsLimiter::new(cfg.performance.max_process_fps);
    let sink = sink as Arc<dyn edge_core::AlertSink>;

    info!(
        addr = %cfg.alerts.listen_addr,
        infer_every = cfg.performance.inference_every_n_frames,
        adaptive = cfg.performance.adaptive_inference,
        ring_secs = cfg.performance.ring_buffer_seconds,
        "edge camera running; GET /metrics for pipeline stats"
    );

    let mut last_alert: HashMap<AlertKind, Instant> = HashMap::new();
    const ALERT_COOLDOWN: Duration = Duration::from_secs(8);
    let mut frame_count = 0u64;
    loop {
        if cli.max_frames > 0 && frame_count >= cli.max_frames {
            break;
        }
        limiter.pace().await;

        let frame = camera.next_frame().await?;
        if !frame.validate() {
            metrics.dropped_frames.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            warn!("skipped invalid frame buffer");
            continue;
        }

        if let Some(ring) = ring.as_mut() {
            ring.push(&frame);
            metrics.set_ring_len(ring.len());
        }

        let motion = scene.motion_score(&frame);
        let run_infer = scheduler.should_run_inference(&cfg.performance, motion);
        let infer_start = Instant::now();
        let (detections, ran) =
            scheduler.detections(run_infer, || detector.detect(&frame))?;
        metrics.record_inference(infer_start.elapsed(), ran);

        let (_analysis, alert_list) =
            scene.analyze_frame(&cfg, &frame, detections, motion);
        metrics.record_frame();

        for mut alert in alert_list {
            let now = Instant::now();
            if last_alert
                .get(&alert.kind)
                .is_some_and(|t| now.duration_since(*t) < ALERT_COOLDOWN)
            {
                continue;
            }
            last_alert.insert(alert.kind, now);

            if let Some(ring) = ring.as_ref() {
                if let Some(clip) = ring.materialize_clip(&cfg.performance.clip_dir, &alert.id) {
                    alert = alert.with_metadata(serde_json::json!({
                        "pre_alert_clip_dir": clip,
                        "pre_alert_frames": ring.len(),
                    }));
                }
            }

            if let Ok(jpeg) = encode_jpeg_rgb(&frame, 85) {
                let path = alerts::save_snapshot(&cfg.alerts.snapshot_dir, &alert.id, &jpeg);
                alert = alert.with_snapshot(path);
            }
            sink.emit(alert, Some(&frame)).await;
        }
        frame_count += 1;
    }

    Ok(())
}
