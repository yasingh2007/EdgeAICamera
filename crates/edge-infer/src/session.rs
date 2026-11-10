#[cfg(feature = "onnx")]
use anyhow::{Context, Result};
#[cfg(feature = "onnx")]
use edge_core::InferenceConfig;
#[cfg(feature = "onnx")]
use std::path::Path;

#[cfg(feature = "onnx")]
pub fn build_onnx_session(cfg: &InferenceConfig, path: &Path) -> Result<ort::Session> {
    let mut builder = ort::Session::builder()?
        .with_optimization_level(ort::GraphOptimizationLevel::Level3)?;

    let providers = if cfg.execution_providers.is_empty() {
        vec!["cpu".to_string()]
    } else {
        cfg.execution_providers.clone()
    };

    let mut eps = Vec::new();
    for name in providers {
        let key = name.to_ascii_lowercase();
        match key.as_str() {
            #[cfg(feature = "tensorrt")]
            "tensorrt" => {
                use ort::execution_providers::TensorRTExecutionProvider;
                let mut trt = TensorRTExecutionProvider::default();
                if cfg.tensorrt_fp16 {
                    trt = trt.with_fp16(true);
                }
                if cfg.tensorrt_int8 {
                    trt = trt.with_int8(true);
                }
                if let Some(ref cache) = cfg.tensorrt_engine_cache_path {
                    trt = trt
                        .with_engine_cache(true)
                        .with_engine_cache_path(cache.clone());
                }
                eps.push(trt.build());
                tracing::info!("ORT execution provider: TensorRT");
            }
            #[cfg(feature = "cuda")]
            "cuda" => {
                use ort::execution_providers::CUDAExecutionProvider;
                eps.push(CUDAExecutionProvider::default().build());
                tracing::info!("ORT execution provider: CUDA");
            }
            "cpu" => tracing::debug!("ORT CPU fallback requested"),
            other if matches!(other, "cuda" | "tensorrt") => {
                tracing::warn!(
                    provider = other,
                    "execution provider requested but crate built without cuda/tensorrt features"
                );
            }
            other => tracing::warn!(provider = other, "unknown ORT execution provider"),
        }
    }

    if !eps.is_empty() {
        builder = builder
            .with_execution_providers(eps)
            .context("register ORT execution providers")?;
    }

    builder
        .commit_from_file(path)
        .with_context(|| format!("load ONNX {}", path.display()))
}
