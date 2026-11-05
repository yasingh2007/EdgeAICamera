use async_trait::async_trait;

use crate::{AlertEvent, AppConfig, FrameAnalysis, VideoFrame};

#[async_trait]
pub trait AlertSink: Send + Sync {
    async fn emit(&self, event: AlertEvent, frame: Option<&VideoFrame>);
}

#[async_trait]
pub trait FrameAnalyzer: Send + Sync {
    async fn analyze(&mut self, frame: &VideoFrame) -> FrameAnalysis;
}

pub struct PipelineContext<'a> {
    pub config: &'a AppConfig,
}
