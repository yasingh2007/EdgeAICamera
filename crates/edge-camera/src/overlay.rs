use bytes::Bytes;
use edge_core::{Detection, VideoFrame};
use image::{Rgb, RgbImage};
use imageproc::drawing::{draw_hollow_rect_mut, draw_line_segment_mut};
use imageproc::rect::Rect;

pub fn encode_live_jpeg(
    frame: &VideoFrame,
    detections: &[Detection],
    zone: &[[f32; 2]],
    person_class: u32,
    package_classes: &[u32],
    quality: u8,
) -> anyhow::Result<Bytes> {
    let mut img = RgbImage::from_raw(frame.width, frame.height, frame.data.to_vec())
        .ok_or_else(|| anyhow::anyhow!("invalid frame"))?;
    draw_zone(&mut img, zone, [48, 200, 100]);
    for det in detections {
        let color = if det.class_id == person_class {
            [255, 72, 72]
        } else if package_classes.contains(&det.class_id) {
            [72, 150, 255]
        } else {
            [200, 200, 80]
        };
        draw_detection(&mut img, det, color);
    }
    let rgb = img.into_raw();
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode(&rgb, frame.width, frame.height, image::ExtendedColorType::Rgb8)?;
    Ok(Bytes::from(buf))
}

fn draw_zone(img: &mut RgbImage, polygon: &[[f32; 2]], rgb: [u8; 3]) {
    if polygon.len() < 2 {
        return;
    }
    let w = img.width() as f32;
    let h = img.height() as f32;
    let color = Rgb(rgb);
    let n = polygon.len();
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        draw_line_segment_mut(
            img,
            (a[0] * w, a[1] * h),
            (b[0] * w, b[1] * h),
            color,
        );
    }
}

fn draw_detection(img: &mut RgbImage, det: &Detection, rgb: [u8; 3]) {
    let w = img.width();
    let h = img.height();
    let x = (det.bbox[0] * w as f32) as i32;
    let y = (det.bbox[1] * h as f32) as i32;
    let bw = (det.bbox[2] * w as f32).max(2.0) as u32;
    let bh = (det.bbox[3] * h as f32).max(2.0) as u32;
    let rect = Rect::at(x, y).of_size(bw, bh);
    draw_hollow_rect_mut(img, rect, Rgb(rgb));
}