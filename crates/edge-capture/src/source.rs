use async_trait::async_trait;
use edge_core::VideoFrame;

#[async_trait]
pub trait FrameSource: Send {
    async fn next_frame(&mut self) -> anyhow::Result<VideoFrame>;
}
