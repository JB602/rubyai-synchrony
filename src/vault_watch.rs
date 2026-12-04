use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

use eframe::egui;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

const CLEAN: u8 = 0;
const CHANGED: u8 = 1;
const FAILED: u8 = 2;

#[derive(Default)]
pub struct VaultWatch {
    root: Option<PathBuf>,
    native: Option<Native>,
}

struct Native {
    _watcher: RecommendedWatcher,
    pending: Arc<AtomicU8>,
}

impl VaultWatch {
    pub fn attach(&mut self, root: &Path, ctx: &egui::Context) -> bool {
        if self.root.as_deref() == Some(root) {
            return false;
        }
        self.root = Some(root.to_owned());
        self.native = Self::start(root, ctx).ok();
        // Reconcile anything that changed between opening the vault and subscribing.
        true
    }

    pub fn needs_refresh(&mut self) -> bool {
        let Some(native) = &self.native else {
            return false;
        };
        match native.pending.swap(CLEAN, Ordering::AcqRel) {
            FAILED => {
                self.native = None;
                true
            }
            CHANGED => true,
            _ => false,
        }
    }

    pub fn is_native(&self) -> bool {
        self.native.is_some()
    }

    fn start(root: &Path, ctx: &egui::Context) -> notify::Result<Native> {
        let root = fs::canonicalize(root).map_err(notify::Error::io)?;
        let watched_root = root.clone();
        let ctx = ctx.clone();
        let pending = Arc::new(AtomicU8::new(CLEAN));
        let signal = pending.clone();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let state = match event {
                Err(_) => FAILED,
                Ok(event) if event.need_rescan() => CHANGED,
                Ok(event) if matches!(event.kind, EventKind::Access(_)) => CLEAN,
                Ok(event)
                    if event.paths.iter().any(|path| path == &watched_root)
                        && (event.kind.is_remove() || !watched_root.exists()) =>
                {
                    FAILED
                }
                Ok(event)
                    if event.paths.is_empty()
                        || event.paths.iter().any(|path| {
                            path.strip_prefix(&watched_root).is_ok_and(|rel| {
                                !rel.iter().any(|part| {
                                    let part = part.to_string_lossy();
                                    part.starts_with('.')
                                        || part == "node_modules"
                                        || part == "target"
                                })
                            })
                        }) =>
                {
                    CHANGED
                }
                _ => CLEAN,
            };
            if state != CLEAN && signal.fetch_max(state, Ordering::Release) == CLEAN {
                ctx.request_repaint();
            }
        })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;
        Ok(Native {
            _watcher: watcher,
            pending,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn detects_external_file_replacement_and_new_subfolders() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("note.md");
        fs::write(&path, "old").unwrap();
        let mut watch = VaultWatch::default();
        assert!(watch.attach(root.path(), &egui::Context::default()));
        assert!(watch.is_native());
        let replacement = root.path().join(".editor-save");
        fs::write(&replacement, "new").unwrap();
        fs::rename(replacement, &path).unwrap();
        wait_for_change(&mut watch);

        let folder = root.path().join("new-folder");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("nested.md"), "nested note").unwrap();
        wait_for_change(&mut watch);
    }

    fn wait_for_change(watch: &mut VaultWatch) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if watch.needs_refresh() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no filesystem change received");
    }
}
