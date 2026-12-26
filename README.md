# Edge AI Security Camera

Rust + on-device AI for **intruder**, **package theft**, **fall**, and **abnormal activity** detection. Runs fully **local** on Raspberry Pi or Jetson Nano — no cloud upload required.

## Architecture

```mermaid
flowchart LR
  Cam[Camera V4L2 / GStreamer / Mock] --> Frame[RGB frames]
  Frame --> Motion[Motion estimator]
  Frame --> Infer[ONNX YOLO or heuristic]
  Infer --> Scene[Scene engine]
  Motion --> Scene
  Scene --> Alerts[JSON log + snapshots]
  Scene --> API[Local HTTP /events]
```

| Crate | Role |
|-------|------|
| `edge-camera` | Main daemon + local alert API |
| `edge-capture` | V4L2, Jetson GStreamer, or mock camera |
| `edge-infer` | ONNX Runtime (optional) + dev heuristic detector |
| `edge-detect` | Intruder, package theft, fall, abnormal logic |
| `edge-core` | Config, types, geometry |

## Quick start (dev / Windows / macOS)

1. [Install Rust](https://rustup.rs/).
2. Copy config: `cp config.example.toml config.toml`
3. Run with synthetic camera (no hardware):

```bash
cargo run -p edge-camera --features mock
```

4. In another terminal:

```bash
curl http://127.0.0.1:8765/health
curl http://127.0.0.1:8765/events
curl http://127.0.0.1:8765/metrics
```

Open **http://127.0.0.1:8765/** for the local dashboard (live MJPEG, events, thumbnails). Zone editor: **/zone-editor**.

Alerts append to `data/events.jsonl` and JPEG snapshots land in `data/snapshots/`. Pre-alert frame sequences land in `data/clips/{alert-id}/` when `[performance].ring_buffer_enabled` is true.

## Local UX (no cloud)

| URL | Purpose |
|-----|---------|
| `/` | Dashboard — live view, recent alerts with snapshot thumbnails |
| `/live` | MJPEG stream with on-device detection overlays |
| `/live/ws` | WebSocket JSON: detections, motion, zone polygon |
| `/live/snapshot` | Single latest overlay frame (for zone editor) |
| `/zone-editor` | Click polygon corners; saves to `config.toml` |
| `/snapshots/{uuid}.jpg` | Alert thumbnail |
| `/api/zones` | GET/POST monitored polygon |

Optional **`[actions]`** (default `enabled = false`): LAN webhooks, Home Assistant incoming webhook, self-hosted ntfy, or MQTT (`cargo build --features mqtt-actions`). No third-party cloud is required.

## Reliability & ops

| Feature | How |
|--------|-----|
| **Metrics** | `GET /metrics` — fps, frame/inference latency, drops, alerts, config reload count |
| **Hot reload** | `[ops].hot_reload` — SIGHUP (Linux), config file watch, or `POST /admin/reload` |
| **Tests** | `cargo test --workspace --features mock` |
| **CI** | GitHub Actions: tests + `aarch64-unknown-linux-gnu` cross-check |

Hot reload updates zones, detectors, performance, actions, and alert paths. **Restart** required to change camera device, ONNX model path, or HTTP listen address.

Linux reload without API:

```bash
kill -HUP $(pidof edge-camera)
```

Optional token on reload:

```bash
curl -X POST http://127.0.0.1:8765/admin/reload -H "X-Edge-Token: change-me"
```

## Edge performance

Tuned for Raspberry Pi and Jetson without cloud offload:

| Feature | Config | Effect |
|--------|--------|--------|
| **Inference skip** | `[performance].inference_every_n_frames` | YOLO runs every N frames; motion + rules run every frame using cached detections |
| **Adaptive infer** | `adaptive_inference` + `high_motion_threshold` | Extra inference passes when motion spikes |
| **FPS cap** | `max_process_fps` | Limits CPU use (e.g. `15` on Pi 4) |
| **MJPEG capture** | `[camera].pixel_format = "auto"` | V4L2 negotiates MJPEG first, decodes locally |
| **TensorRT / CUDA** | `[inference].execution_providers` | Jetson: build with `--features jetson`, use `["tensorrt","cuda"]`; optional `tensorrt_fp16` / `tensorrt_engine_cache_path` |
| **Pre-alert ring** | `ring_buffer_seconds`, `clip_dir` | JPEG ring buffer; on alert, writes `data/clips/{uuid}/*.jpg` |

Jetson example:

```toml
[inference]
execution_providers = ["tensorrt", "cuda"]
tensorrt_fp16 = true
tensorrt_engine_cache_path = "data/trt_cache"

[performance]
inference_every_n_frames = 2
max_process_fps = 20
ring_buffer_seconds = 10.0
```

Pi USB camera: keep `inference_every_n_frames` at 3–5 and `pixel_format = "auto"`. Use an INT8 ONNX model for further speed (export/quantize outside this repo; see `models/README.md`).

## Raspberry Pi

```bash
rustup target add aarch64-unknown-linux-gnu   # or armv7 as appropriate
cp config.example.toml config.toml
# Place YOLOv8n ONNX — see models/README.md
cargo build --release -p edge-camera --features rpi
./target/release/edge-camera --config config.toml
```

- USB camera: set `[camera] device = "/dev/video0"`.
- Enable ONNX: `--features rpi` (includes `v4l2` + `onnx`).
- Tune `[zones].intruder_polygon` for your porch/door region (normalized 0–1 coordinates).

## Jetson Nano

```bash
cargo build --release -p edge-camera --features jetson
export EDGE_CAMERA_GST_PIPELINE="nvarguscamerasrc ! nvvidconv ! video/x-raw,width=640,height=480 ! videoconvert ! video/x-raw,format=RGB ! fdsink fd=1"
./target/release/edge-camera
```

Use TensorRT / CUDA execution providers in ONNX Runtime on Jetson for best FPS (configure ORT env vars for your JetPack version).

## Detection behavior

- **Intruder** — COCO `person` inside configured polygon above confidence threshold.
- **Package theft** — package-class object stationary, person approaches, object vanishes within window.
- **Fall** — person was upright (tall bbox), then bbox becomes wide/horizontal for several frames.
- **Abnormal activity** — loitering in zone or motion spike vs rolling baseline.

All processing stays on the device. The HTTP server binds to `127.0.0.1` by default; change `alerts.listen_addr` only on trusted LANs.

## Configuration

See `config.example.toml` for camera, model path, zones, per-detector thresholds, and alert paths.

## systemd (Pi)

```ini
[Unit]
Description=Edge AI Security Camera
After=network.target

[Service]
WorkingDirectory=/opt/edge-camera
ExecStart=/opt/edge-camera/edge-camera --config /opt/edge-camera/config.toml
Restart=on-failure
Environment=RUST_LOG=info

[Install]
WantedBy=multi-user.target
```

## License

MIT
