# ONNX models (local only)

This project runs inference **entirely on-device**. You must place model files here yourself (they are not bundled due to size and licensing).

## Recommended: YOLOv8n (person + objects)

1. Export or download `yolov8n.onnx` (640×640 input).
2. Save as `models/yolov8n.onnx`.
3. Point `inference.model_path` in your config to that file.

Ultralytics export example (on a dev machine):

```bash
pip install ultralytics
yolo export model=yolov8n.pt format=onnx imgsz=640
```

## Raspberry Pi

- Prefer **YOLOv8n** or **YOLOv8n-int8** if you convert with ONNX Runtime quantization.
- Build with: `cargo build --release --features rpi`
- Use `--features mock` on desktop for pipeline testing without a camera.

## Jetson Nano

- Install JetPack and use ONNX Runtime with CUDA/TensorRT execution providers when available.
- Build with: `cargo build --release --features jetson`
- For GStreamer CSI cameras, set `EDGE_CAMERA_GST_PIPELINE` (see README).

## Without a model

Motion-based heuristics still run, but **person/package/fall** logic works best with ONNX detections enabled.
