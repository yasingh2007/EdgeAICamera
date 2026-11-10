//! V4L2 mmap capture (Linux). Prefer MJPEG on Pi USB cameras to save bus bandwidth.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::io::AsRawFd;

use anyhow::{Context, Result};
use async_trait::async_trait;
use edge_core::{CameraConfig, VideoFrame};
use nix::ioctl_readwrite;
use nix::libc::{c_int, c_ulong, size_t};

use crate::FrameSource;
use crate::mock::now_ms;

const VIDIOC_QUERYCAP: c_ulong = 0x80685600;
const VIDIOC_S_FMT: c_ulong = 0xC0CC5605;
const VIDIOC_REQBUFS: c_ulong = 0xC0145608;
const VIDIOC_QUERYBUF: c_ulong = 0xC0445609;
const VIDIOC_QBUF: c_ulong = 0xC044560F;
const VIDIOC_DQBUF: c_ulong = 0xC0445611;
const VIDIOC_STREAMON: c_ulong = 0x40045612;
const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;
const V4L2_MEMORY_MMAP: u32 = 1;
const V4L2_PIX_FMT_RGB24: u32 = u32::from_le_bytes(*b"RGB3");
const V4L2_PIX_FMT_MJPEG: u32 = u32::from_le_bytes(*b"MJPG");

#[repr(C)]
struct V4l2Capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus_info: [u8; 32],
    version: u32,
    capabilities: u32,
    device_caps: u32,
    reserved: [u32; 3],
}

#[repr(C)]
struct V4l2PixFormat {
    width: u32,
    height: u32,
    pixelformat: u32,
    field: u32,
    bytesperline: u32,
    sizeimage: u32,
    colorspace: u32,
    priv_: u32,
    flags: u32,
    ycbcr_enc: u32,
    quantization: u32,
    xfer_func: u32,
}

#[repr(C)]
struct V4l2Format {
    type_: u32,
    fmt: V4l2PixFormat,
}

#[repr(C)]
struct V4l2RequestBuffers {
    count: u32,
    type_: u32,
    memory: u32,
    reserved: [u32; 2],
}

#[repr(C)]
struct V4l2Buffer {
    index: u32,
    type_: u32,
    bytesused: u32,
    flags: u32,
    field: u32,
    timestamp_sec: u64,
    timestamp_usec: u64,
    timecode: [u32; 4],
    sequence: u32,
    memory: u32,
    m: V4l2PlaneUnion,
    length: u32,
    reserved2: u32,
    reserved: u32,
}

#[repr(C)]
union V4l2PlaneUnion {
    offset: u32,
    userptr: size_t,
    fd: c_int,
}

ioctl_readwrite!(vidioc_querycap, VIDIOC_QUERYCAP, V4l2Capability);
ioctl_readwrite!(vidioc_s_fmt, VIDIOC_S_FMT, V4l2Format);
ioctl_readwrite!(vidioc_reqbufs, VIDIOC_REQBUFS, V4l2RequestBuffers);
ioctl_readwrite!(vidioc_querybuf, VIDIOC_QUERYBUF, V4l2Buffer);
ioctl_readwrite!(vidioc_qbuf, VIDIOC_QBUF, V4l2Buffer);
ioctl_readwrite!(vidioc_dqbuf, VIDIOC_DQBUF, V4l2Buffer);

pub struct V4l2Camera {
    file: File,
    width: u32,
    height: u32,
    mjpeg: bool,
    maps: Vec<Vec<u8>>,
}

impl V4l2Camera {
    pub fn open(cfg: &CameraConfig) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&cfg.device)
            .with_context(|| format!("open {}", cfg.device))?;
        let fd = file.as_raw_fd();

        let mut cap = V4l2Capability {
            driver: [0; 16],
            card: [0; 32],
            bus_info: [0; 32],
            version: 0,
            capabilities: 0,
            device_caps: 0,
            reserved: [0; 3],
        };
        unsafe { vidioc_querycap(fd, &mut cap)? };

        let (fmt, mjpeg) = select_format(fd, cfg)?;
        tracing::info!(
            device = %cfg.device,
            mjpeg,
            width = fmt.fmt.width,
            height = fmt.fmt.height,
            "V4L2 format negotiated"
        );

        let mut req = V4l2RequestBuffers {
            count: 4,
            type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            memory: V4L2_MEMORY_MMAP,
            reserved: [0; 2],
        };
        unsafe { vidioc_reqbufs(fd, &mut req)? };

        let mut maps = Vec::with_capacity(req.count as usize);
        for i in 0..req.count {
            let mut buf = V4l2Buffer {
                index: i,
                type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                bytesused: 0,
                flags: 0,
                field: 0,
                timestamp_sec: 0,
                timestamp_usec: 0,
                timecode: [0; 4],
                sequence: 0,
                memory: V4L2_MEMORY_MMAP,
                m: V4l2PlaneUnion { offset: 0 },
                length: 0,
                reserved2: 0,
                reserved: 0,
            };
            unsafe { vidioc_querybuf(fd, &mut buf)? };
            let len = buf.length as usize;
            let ptr = unsafe {
                nix::libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    nix::libc::PROT_READ | nix::libc::PROT_WRITE,
                    nix::libc::MAP_SHARED,
                    fd,
                    buf.m.offset as i64,
                )
            };
            if ptr == nix::libc::MAP_FAILED {
                return Err(io::Error::last_os_error()).context("mmap v4l2 buffer")?;
            }
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr as *mut u8, len) };
            maps.push(slice.to_vec());
            unsafe { vidioc_qbuf(fd, &mut buf)? };
        }

        let mut type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        unsafe {
            nix::libc::ioctl(fd, VIDIOC_STREAMON as _, &mut type_);
        }

        Ok(Self {
            file,
            width: fmt.fmt.width,
            height: fmt.fmt.height,
            mjpeg,
            maps,
        })
    }
}

fn select_format(fd: i32, cfg: &CameraConfig) -> Result<(V4l2Format, bool)> {
    let order: Vec<(u32, bool)> = match cfg.pixel_format.to_ascii_lowercase().as_str() {
        "mjpeg" => vec![(V4L2_PIX_FMT_MJPEG, true)],
        "rgb24" => vec![(V4L2_PIX_FMT_RGB24, false)],
        _ => vec![(V4L2_PIX_FMT_MJPEG, true), (V4L2_PIX_FMT_RGB24, false)],
    };
    let mut last_err: Option<anyhow::Error> = None;
    for (fourcc, mjpeg) in order {
        let mut fmt = V4l2Format {
            type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            fmt: V4l2PixFormat {
                width: cfg.width,
                height: cfg.height,
                pixelformat: fourcc,
                field: 0,
                bytesperline: 0,
                sizeimage: 0,
                colorspace: 0,
                priv_: 0,
                flags: 0,
                ycbcr_enc: 0,
                quantization: 0,
                xfer_func: 0,
            },
        };
        match unsafe { vidioc_s_fmt(fd, &mut fmt) } {
            Ok(()) => return Ok((fmt, mjpeg)),
            Err(e) => last_err = Some(e.into()),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no V4L2 pixel format accepted")))
}

fn decode_frame(mjpeg: bool, raw: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    if mjpeg {
        let img = image::load_from_memory(raw).context("decode MJPEG frame")?;
        let rgb = img.to_rgb8();
        let expected = (width as usize) * (height as usize) * 3;
        let bytes = rgb.into_raw();
        if bytes.len() != expected {
            tracing::warn!(
                got = bytes.len(),
                expected,
                "MJPEG decode size mismatch; using decoded dimensions"
            );
        }
        Ok(bytes)
    } else {
        Ok(raw.to_vec())
    }
}

#[async_trait]
impl FrameSource for V4l2Camera {
    async fn next_frame(&mut self) -> Result<VideoFrame> {
        let fd = self.file.as_raw_fd();
        let mut buf = V4l2Buffer {
            index: 0,
            type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            bytesused: 0,
            flags: 0,
            field: 0,
            timestamp_sec: 0,
            timestamp_usec: 0,
            timecode: [0; 4],
            sequence: 0,
            memory: V4L2_MEMORY_MMAP,
            m: V4l2PlaneUnion { offset: 0 },
            length: 0,
            reserved2: 0,
            reserved: 0,
        };
        unsafe { vidioc_dqbuf(fd, &mut buf)? };
        let idx = buf.index as usize;
        let used = buf.bytesused as usize;
        let slice = &self.maps[idx][..used.min(self.maps[idx].len())];
        let rgb = decode_frame(self.mjpeg, slice, self.width, self.height)?;
        unsafe { vidioc_qbuf(fd, &mut buf)? };
        Ok(VideoFrame::from_rgb24(
            self.width,
            self.height,
            now_ms(),
            rgb,
        ))
    }
}
