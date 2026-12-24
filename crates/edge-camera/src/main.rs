mod actions_sink;
mod alerts;
mod live;
mod metrics;
mod overlay;
mod performance;
mod reload;
mod ring_buffer;
mod runtime;
mod server;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use clap::Parser;
use edge_capture::open_camera;
use edge_core::{encode_jpeg_rgb, AlertKind, AppConfig};
use edge_detect::SceneEngine;
use edge_infer::build_detector;
use live::live_channel;
use performance::{FpsLimiter, InferenceScheduler};
use reload::spawn_reload_listeners;
use ring_buffer::FrameRingBuffer;
use runtime::RuntimeHandle;
use server::{AppState, spawn_with_addr};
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

    let runtime = Arc::new(RuntimeHandle::new(
        cfg.clone(),
        cli.config.clone(),
        metrics::PipelineMetrics::shared(),
    ));
    let recent_events: Arc<RwLock<Vec<edge_core::AlertEvent>>> =
        Arc::new(RwLock::new(Vec::new()));
    let sink = Arc::new(alerts::CompositeSink::new(
        &cfg.alerts,
        runtime.actions.clone(),
        recent_events.clone(),
    )?);

    let (live_tx, live_rx) = live_channel();
    let admin_token = cfg.ops.admin_token.clone();
    let ops = cfg.ops.clone();

    let app_state = Arc::new(AppState {
        recent: recent_events.clone(),
        live_rx,
        runtime: runtime.clone(),
        admin_token,
    });
    spawn_with_addr(cfg.alerts.listen_addr.clone(), app_state);
    spawn_reload_listeners(runtime.clone(), ops);

    let mut camera = open_camera(&cfg.camera)?;
    let mut detector = build_detector(&cfg.inference)?;
    let mut scene = SceneEngine::new();
    let mut scheduler = InferenceScheduler::new();
    let mut ring = if cfg.performance.ring_buffer_enabled {
        Some(FrameRingBuffer::new(&cfg.performance, cfg.camera.fps))
    } else {
        None
    };
    let mut limiter = FpsLimiter::new(cfg.performance.max_process_fps);
    let sink = sink as Arc<dyn edge_core::AlertSink>;

    info!(
        addr = %cfg.alerts.listen_addr,
        ui = format!("http://{}/", cfg.alerts.listen_addr),
        hot_reload = cfg.ops.hot_reload,
        "edge camera running"
    );

    let mut last_alert: HashMap<AlertKind, Instant> = HashMap::new();
    const ALERT_COOLDOWN: Duration = Duration::from_secs(8);
    let mut frame_count = 0u64;

    loop {
        if cli.max_frames > 0 && frame_count >= cli.max_frames {
            break;
        }
        let frame_start = Instant::now();
        let runtime_cfg = runtime.snapshot_config().await;
        limiter.set_max_fps(runtime_cfg.performance.max_process_fps);

        limiter.pace().await;

        let frame = camera.next_frame().await?;
        if !frame.validate() {
            runtime
                .metrics
                .dropped_frames
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            warn!("skipped invalid frame buffer");
            continue;
        }

        if let Some(ring) = ring.as_mut() {
            ring.push(&frame);
            runtime.metrics.set_ring_len(ring.len());
        }

        let motion = scene.motion_score(&frame);
        let run_infer = scheduler.should_run_inference(&runtime_cfg.performance, motion);
        let infer_start = Instant::now();
        let (detections, ran) =
            scheduler.detections(run_infer, || detector.detect(&frame))?;
        runtime
            .metrics
            .record_inference(infer_start.elapsed(), ran);

        let (_analysis, alert_list) =
            scene.analyze_frame(&runtime_cfg, &frame, detections.clone(), motion);

        if let Ok(jpeg) = overlay::encode_live_jpeg(
            &frame,
            &detections,
            &runtime_cfg.zones.intruder_polygon,
            runtime_cfg.inference.person_class_id,
            &runtime_cfg.inference.package_class_ids,
            78,
        ) {
            let _ = live_tx.send(live::LiveFrame {
                jpeg,
                detections,
                motion_score: motion,
                timestamp_ms: frame.timestamp_ms,
            });
        }

        runtime.metrics.record_frame(frame_start.elapsed());

        for mut alert in alert_list {
            let now = Instant::now();
            if last_alert
                .get(&alert.kind)
                .is_some_and(|t| now.duration_since(*t) < ALERT_COOLDOWN)
            {
                runtime.metrics.record_alert_suppressed();
                continue;
            }
            last_alert.insert(alert.kind, now);

            if let Some(ring) = ring.as_ref() {
                if let Some(clip) =
                    ring.materialize_clip(&runtime_cfg.performance.clip_dir, &alert.id)
                {
                    alert = alert.with_metadata(serde_json::json!({
                        "pre_alert_clip_dir": clip,
                        "pre_alert_frames": ring.len(),
                    }));
                }
            }

            if let Ok(jpeg) = encode_jpeg_rgb(&frame, 85) {
                let path =
                    alerts::save_snapshot(&runtime_cfg.alerts.snapshot_dir, &alert.id, &jpeg);
                alert = alert.with_snapshot(path);
            }
            sink.emit(alert, Some(&frame)).await;
            runtime.metrics.record_alert_emitted();
        }
        frame_count += 1;
    }

    Ok(())
}