use edge_capture::{FrameSource, MockCamera};
use edge_core::{AlertKind, AppConfig};
use edge_detect::SceneEngine;
use edge_infer::build_detector;

#[tokio::test]
async fn mock_camera_triggers_intruder_detection() {
    let root = env!("CARGO_MANIFEST_DIR");
    let cfg =
        AppConfig::load(format!("{root}/../../config.example.toml")).expect("example config");
    let mut camera = MockCamera::new(cfg.camera.width, cfg.camera.height, 30);
    let mut detector = build_detector(&cfg.inference).expect("detector");
    let mut scene = SceneEngine::new();

    let mut saw_intruder = false;
    for _ in 0..40 {
        let frame = camera.next_frame().await.expect("frame");
        let detections = detector.detect(&frame).expect("detect");
        let motion = scene.motion_score(&frame);
        let (_, alerts) = scene.analyze_frame(&cfg, &frame, detections, motion);
        if alerts.iter().any(|a| a.kind == AlertKind::Intruder) {
            saw_intruder = true;
            break;
        }
    }
    assert!(saw_intruder, "mock scene should produce person in zone");
}