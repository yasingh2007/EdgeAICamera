use edge_core::{AlertKind, AppConfig, Detection, VideoFrame};
use edge_detect::SceneEngine;

fn example_config() -> AppConfig {
    let root = env!("CARGO_MANIFEST_DIR");
    AppConfig::load(format!("{root}/../../config.example.toml")).expect("example config")
}

fn person_in_zone() -> Detection {
    Detection {
        class_id: 0,
        label: "person".into(),
        confidence: 0.85,
        bbox: [0.4, 0.4, 0.15, 0.35],
    }
}

#[test]
fn intruder_alert_when_person_inside_zone() {
    let cfg = example_config();
    let mut scene = SceneEngine::new();
    let frame = VideoFrame::from_rgb24(640, 480, 0, vec![40u8; 640 * 480 * 3]);
    let motion = scene.motion_score(&frame);
    let (_, alerts) = scene.analyze_frame(&cfg, &frame, vec![person_in_zone()], motion);
    assert!(
        alerts.iter().any(|a| a.kind == AlertKind::Intruder),
        "expected intruder alert"
    );
}

#[test]
fn no_intruder_when_zone_empty_means_full_frame() {
    let mut cfg = example_config();
    cfg.zones.intruder_polygon = vec![];
    let mut scene = SceneEngine::new();
    let frame = VideoFrame::from_rgb24(640, 480, 0, vec![40u8; 640 * 480 * 3]);
    let motion = scene.motion_score(&frame);
    let (_, alerts) = scene.analyze_frame(&cfg, &frame, vec![person_in_zone()], motion);
    assert!(
        alerts.iter().any(|a| a.kind == AlertKind::Intruder),
        "empty polygon should monitor full frame"
    );
}