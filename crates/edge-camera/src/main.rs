mod alerts;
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

    let recent_events: Arc<RwLock<Vec<edge_core::AlertEvent>>> =
        Arc::new(RwLock::new(Vec::new()));
    let sink = Arc::new(alerts::CompositeSink::new(&cfg.alerts, recent_events.clone())?);
    server::spawn(cfg.alerts.listen_addr.clone(), recent_events.clone());

    let mut camera = open_camera(&cfg.camera)?;
    let mut detector = build_detector(&cfg.inference)?;
    let mut scene = SceneEngine::new();
    let sink = sink as Arc<dyn edge_core::AlertSink>;

    info!(
        addr = %cfg.alerts.listen_addr,
        "edge camera running locally; GET /events for JSON alerts"
    );

    let mut last_alert: HashMap<AlertKind, Instant> = HashMap::new();
    const ALERT_COOLDOWN: Duration = Duration::from_secs(8);
    let mut frame_count = 0u64;
    loop {
        if cli.max_frames > 0 && frame_count >= cli.max_frames {
            break;
        }
        let frame = camera.next_frame().await?;
        if !frame.validate() {
            warn!("skipped invalid frame buffer");
            continue;
        }
        let detections = detector.detect(&frame)?;
        let (_analysis, alert_list) = scene.analyze_frame(&cfg, &frame, detections);
        for mut alert in alert_list {
            let now = Instant::now();
            if last_alert
                .get(&alert.kind)
                .is_some_and(|t| now.duration_since(*t) < ALERT_COOLDOWN)
            {
                continue;
            }
            last_alert.insert(alert.kind, now);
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
