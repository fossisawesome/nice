use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[derive(Debug, Clone)]
pub enum WatchMsg {
    Changed(PathBuf),
    Removed(PathBuf),
}

pub struct Watcher {
    inner: notify::RecommendedWatcher,
    rx: Receiver<notify::Result<notify::Event>>,
}

impl Watcher {
    pub fn new() -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let inner = notify::recommended_watcher(tx).map_err(|e| e.to_string())?;
        Ok(Self { inner, rx })
    }

    pub fn watch(&mut self, path: &std::path::Path) {
        use notify::Watcher as _;
        let _ = self.inner.watch(path, notify::RecursiveMode::NonRecursive);
    }

    /// Drains all pending filesystem events without blocking.
    pub fn poll(&self) -> Vec<WatchMsg> {
        let mut out = Vec::new();
        while let Ok(result) = self.rx.try_recv() {
            let Ok(event) = result else { continue };
            for path in event.paths {
                let msg = match event.kind {
                    notify::EventKind::Remove(_) => WatchMsg::Removed(path),
                    notify::EventKind::Modify(_) | notify::EventKind::Create(_) => WatchMsg::Changed(path),
                    _ => continue,
                };
                out.push(msg);
            }
        }
        out
    }
}
