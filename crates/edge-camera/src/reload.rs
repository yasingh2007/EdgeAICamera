use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use edge_core::OpsConfig;
use tracing::error;

use crate::runtime::RuntimeHandle;

pub fn spawn_reload_listeners(runtime: Arc<RuntimeHandle>, ops: OpsConfig) {
    if !ops.hot_reload {
        return;
    }

    #[cfg(unix)]
    {
        let rt = runtime.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            let mut stream = match signal(SignalKind::hangup()) {
                Ok(s) => s,
                Err(e) => {
                    warn!(error = %e, "SIGHUP listener unavailable");
                    return;
                }
            };
            while stream.recv().await.is_some() {
                if let Err(e) = rt.reload_from_disk().await {
                    error!(error = %e, "SIGHUP config reload failed");
                }
            }
        });
    }

    if ops.watch_config {
        let rt = runtime.clone();
        let debounce = Duration::from_millis(ops.reload_debounce_ms.max(100));
        let path = runtime.path().to_path_buf();
        tokio::spawn(async move {
            watch_config_file(path, debounce, rt).await;
        });
    }
}

async fn watch_config_file(path: PathBuf, debounce: Duration, runtime: Arc<RuntimeHandle>) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    let watch_target = path.clone();
    let thread_path = watch_target.clone();
    std::thread::spawn(move || {
        use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
        let Ok(mut watcher) = RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                if let Ok(ev) = res {
                    if matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                        let _ = tx.send(());
                    }
                }
            },
            Config::default(),
        ) else {
            return;
        };
        let parent = thread_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| thread_path.clone());
        if watcher.watch(&parent, RecursiveMode::NonRecursive).is_err() {
            return;
        }
        loop {
            std::thread::park();
        }
    });

    let mut last_fire = tokio::time::Instant::now() - debounce;
    while rx.recv().await.is_some() {
        let now = tokio::time::Instant::now();
        if now.duration_since(last_fire) < debounce {
            continue;
        }
        last_fire = now;
        tokio::time::sleep(debounce).await;
        if watch_target.exists() {
            if let Err(e) = runtime.reload_from_disk().await {
                error!(error = %e, "watched config reload failed");
            }
        }
    }
}