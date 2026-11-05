use std::sync::Arc;

use bytes::Bytes;

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub timestamp_ms: u64,
    /// RGB24 row-major
    pub data: Arc<[u8]>,
}

impl VideoFrame {
    pub fn from_rgb24(width: u32, height: u32, timestamp_ms: u64, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            timestamp_ms,
            data: data.into(),
        }
    }

    pub fn expected_len(&self) -> usize {
        (self.width as usize) * (self.height as usize) * 3
    }

    pub fn validate(&self) -> bool {
        self.data.len() == self.expected_len()
    }
}

pub fn encode_jpeg_rgb(frame: &VideoFrame, quality: u8) -> anyhow::Result<Bytes> {
    use image::{ImageBuffer, Rgb};
    let img: ImageBuffer<Rgb<u8>, _> =
        ImageBuffer::from_raw(frame.width, frame.height, frame.data.to_vec())
            .ok_or_else(|| anyhow::anyhow!("invalid RGB buffer"))?;
    let mut buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    encoder.encode(
        img.as_raw(),
        frame.width,
        frame.height,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(Bytes::from(buf))
}
