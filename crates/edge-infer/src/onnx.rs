#[cfg(feature = "onnx")]
use anyhow::{Context, Result};
#[cfg(feature = "onnx")]
use edge_core::{Detection, InferenceConfig, VideoFrame};
#[cfg(feature = "onnx")]
use std::path::Path;

#[cfg(feature = "onnx")]
use crate::ObjectDetector;

#[cfg(feature = "onnx")]
const COCO_LABELS: [&str; 80] = [
    "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck", "boat",
    "traffic light", "fire hydrant", "stop sign", "parking meter", "bench", "bird", "cat",
    "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe", "backpack",
    "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard", "sports ball",
    "kite", "baseball bat", "baseball glove", "skateboard", "surfboard", "tennis racket",
    "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl", "banana", "apple",
    "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza", "donut", "cake", "chair",
    "couch", "potted plant", "bed", "dining table", "toilet", "tv", "laptop", "mouse",
    "remote", "keyboard", "cell phone", "microwave", "oven", "toaster", "sink", "refrigerator",
    "book", "clock", "vase", "scissors", "teddy bear", "hair drier", "toothbrush",
];

#[cfg(feature = "onnx")]
pub struct OnnxYoloDetector {
    session: ort::Session,
    input_w: u32,
    input_h: u32,
    conf: f32,
}

#[cfg(feature = "onnx")]
impl OnnxYoloDetector {
    pub fn new(cfg: &InferenceConfig) -> Result<Self> {
        let path = Path::new(&cfg.model_path);
        let session = ort::Session::builder()?
            .with_optimization_level(ort::GraphOptimizationLevel::Level3)?
            .commit_from_file(path)
            .with_context(|| format!("load ONNX {}", path.display()))?;
        Ok(Self {
            session,
            input_w: cfg.input_width,
            input_h: cfg.input_height,
            conf: cfg.confidence_threshold,
        })
    }

    fn preprocess(frame: &VideoFrame, w: u32, h: u32) -> ndarray::Array4<f32> {
        use image::{imageops::FilterType, ImageBuffer, Rgb};
        let img: ImageBuffer<Rgb<u8>, _> =
            ImageBuffer::from_raw(frame.width, frame.height, frame.data.to_vec())
                .expect("rgb frame");
        let resized = image::imageops::resize(&img, w, h, FilterType::Triangle);
        let mut tensor = ndarray::Array4::<f32>::zeros((1, 3, h as usize, w as usize));
        for (x, y, px) in resized.enumerate_pixels() {
            tensor[[0, 0, y as usize, x as usize]] = px[0] as f32 / 255.0;
            tensor[[0, 1, y as usize, x as usize]] = px[1] as f32 / 255.0;
            tensor[[0, 2, y as usize, x as usize]] = px[2] as f32 / 255.0;
        }
        tensor
    }
}

#[cfg(feature = "onnx")]
impl ObjectDetector for OnnxYoloDetector {
    fn detect(&mut self, frame: &VideoFrame) -> Result<Vec<Detection>> {
        use ort::value::Tensor;
        let input = Self::preprocess(frame, self.input_w, self.input_h);
        let outputs = self
            .session
            .run(ort::inputs![Tensor::from_array(input)?]?)?;
        let output = outputs.values().next().context("empty ONNX output")?;
        let (shape, data) = output.try_extract_tensor::<f32>()?;
        parse_yolov8_output(shape, data, self.input_w, self.input_h, self.conf)
    }
}

#[cfg(feature = "onnx")]
fn parse_yolov8_output(
    shape: &[i64],
    data: &[f32],
    model_w: u32,
    model_h: u32,
    conf: f32,
) -> Result<Vec<Detection>> {
    let mut detections = Vec::new();
    if shape.len() != 3 {
        return Ok(detections);
    }
    let d1 = shape[1] as usize;
    let d2 = shape[2] as usize;
    let (attrs, anchors) = if d1 < d2 { (d1, d2) } else { (d2, d1) };
    if attrs < 6 {
        return Ok(detections);
    }

    let mw = model_w as f32;
    let mh = model_h as f32;

    for a in 0..anchors {
        let get = |attr: usize| -> f32 {
            if d1 < d2 {
                data[attr * anchors + a]
            } else {
                data[a * attrs + attr]
            }
        };
        let cx = get(0);
        let cy = get(1);
        let w = get(2);
        let h = get(3);
        let mut best_cls = 0usize;
        let mut best_score = 0.0f32;
        for c in 4..attrs {
            let score = get(c);
            if score > best_score {
                best_score = score;
                best_cls = c - 4;
            }
        }
        if best_score < conf {
            continue;
        }
        let x = (cx - w / 2.0) / mw;
        let y = (cy - h / 2.0) / mh;
        let nw = w / mw;
        let nh = h / mh;
        let label = COCO_LABELS
            .get(best_cls)
            .copied()
            .unwrap_or("object")
            .to_string();
        detections.push(Detection {
            class_id: best_cls as u32,
            label,
            confidence: best_score,
            bbox: [
                x.clamp(0.0, 1.0),
                y.clamp(0.0, 1.0),
                nw.clamp(0.0, 1.0),
                nh.clamp(0.0, 1.0),
            ],
        });
    }
    Ok(nms(detections, 0.45))
}

#[cfg(feature = "onnx")]
fn nms(mut dets: Vec<Detection>, iou_thresh: f32) -> Vec<Detection> {
    dets.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
    let mut keep = Vec::new();
    while let Some(det) = dets.first().cloned() {
        dets.remove(0);
        keep.push(det.clone());
        dets.retain(|d| edge_core::iou(det.bbox, d.bbox) < iou_thresh);
    }
    keep
}
