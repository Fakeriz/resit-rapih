use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const RECENT_TTL: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Default)]
pub struct RecentRenames {
    inner: Arc<Mutex<HashMap<PathBuf, Instant>>>,
}

impl RecentRenames {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark(&self, path: &Path) {
        if let Ok(mut map) = self.inner.lock() {
            Self::prune(&mut map);
            map.insert(normalize_path_key(path), Instant::now());
        }
    }

    pub fn is_recent(&self, path: &Path) -> bool {
        if let Ok(mut map) = self.inner.lock() {
            Self::prune(&mut map);
            return map.contains_key(&normalize_path_key(path));
        }
        false
    }

    fn prune(map: &mut HashMap<PathBuf, Instant>) {
        let now = Instant::now();
        map.retain(|_, ts| now.saturating_duration_since(*ts) < RECENT_TTL);
    }
}

fn normalize_path_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn is_supported_receipt_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name.starts_with('.') || name.starts_with("~$") {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".tmp")
        || lower.ends_with(".crdownload")
        || lower.ends_with(".part")
        || lower.ends_with(".download")
    {
        return false;
    }
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("pdf" | "jpg" | "jpeg" | "png")
    )
}

pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
    pub watched_dir: PathBuf,
}

impl FolderWatcher {
    pub fn start(
        dir: PathBuf,
        tx: Sender<PathBuf>,
        recent_renames: RecentRenames,
    ) -> Result<Self, String> {
        let inflight: Arc<Mutex<HashMap<PathBuf, Instant>>> = Arc::new(Mutex::new(HashMap::new()));
        let inflight_cb = Arc::clone(&inflight);
        let recent_cb = recent_renames.clone();

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                let Ok(event) = res else {
                    return;
                };
                match event.kind {
                    EventKind::Create(_) | EventKind::Modify(_) => {}
                    _ => return,
                }
                for path in event.paths {
                    if !is_supported_receipt_file(&path) {
                        continue;
                    }
                    if recent_cb.is_recent(&path) {
                        continue;
                    }

                    // Deduplicate rapid modify/create bursts per file
                    {
                        let Ok(mut map) = inflight_cb.lock() else {
                            continue;
                        };
                        let now = Instant::now();
                        map.retain(|_, ts| {
                            now.saturating_duration_since(*ts) < Duration::from_secs(4)
                        });
                        let key = path.clone();
                        if map.contains_key(&key) {
                            continue;
                        }
                        map.insert(key, now);
                    }

                    let tx_clone = tx.clone();
                    let recent_inner = recent_cb.clone();
                    thread::spawn(move || {
                        if wait_for_file_ready(&path, Duration::from_secs(5))
                            && !recent_inner.is_recent(&path)
                        {
                            let _ = tx_clone.send(path);
                        }
                    });
                }
            },
            Config::default(),
        )
        .map_err(|e| format!("Gagal mengaktifkan Auto-Watch: {e}"))?;

        watcher
            .watch(&dir, RecursiveMode::NonRecursive)
            .map_err(|e| format!("Gagal memantau folder {}: {e}", dir.display()))?;

        Ok(Self {
            _watcher: watcher,
            watched_dir: dir,
        })
    }
}

fn wait_for_file_ready(path: &Path, timeout: Duration) -> bool {
    let start = Instant::now();
    let mut last_size: Option<u64> = None;
    let mut stable_ticks = 0u8;

    while start.elapsed() < timeout {
        match fs::metadata(path) {
            Ok(meta) if meta.is_file() && meta.len() > 0 => {
                let size = meta.len();
                if last_size == Some(size) {
                    if File::open(path).is_ok() {
                        stable_ticks += 1;
                        if stable_ticks >= 2 {
                            return true;
                        }
                    }
                } else {
                    last_size = Some(size);
                    stable_ticks = 0;
                }
            }
            _ => {
                last_size = None;
                stable_ticks = 0;
            }
        }
        thread::sleep(Duration::from_millis(120));
    }

    File::open(path).is_ok()
}
