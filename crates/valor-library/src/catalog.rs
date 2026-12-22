use crate::{
    parser::{local_name, LocalName},
    scanner::scan_directory,
    watcher::{ActiveWatcher, FolderWatchConfig},
};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};
use valor_core::{path_is_within, Database, MediaItem};
pub type Roots = [PathBuf; 4];
pub const CATS: [&str; 4] = ["Movies", "Web Series", "K-Dramas", "Anime"];
#[derive(Clone)]
pub struct Video {
    pub item: MediaItem,
    pub name: LocalName,
    pub available: bool,
}
#[derive(Clone)]
pub struct Group {
    pub key: String,
    pub cat: usize,
    pub title: String,
    pub year: Option<u32>,
    pub files: Vec<Video>,
    pub added: i64,
}
pub struct Library {
    pub groups: Vec<Group>,
    pub status: [String; 4],
}

pub fn groups(db: &Database, roots: &Roots) -> Result<Vec<Group>, String> {
    let mut all = BTreeMap::<String, Group>::new();
    let mut items = db.get_all_items().map_err(|e| e.to_string())?;
    items.retain(|v| !v.is_missing);
    let mut items: Vec<_> = items
        .into_iter()
        .filter_map(|item| {
            let path = Path::new(&item.file_path);
            let cat = roots
                .iter()
                .position(|root| !root.as_os_str().is_empty() && path_is_within(path, root))?;
            Some((cat, path.is_file(), item))
        })
        .collect();
    items.sort_by_key(|(_, available, _)| !*available);
    let mut seen = HashSet::new();
    for (cat, available, item) in items {
        let path = Path::new(&item.file_path);
        if !seen.insert(item.fingerprint.clone()) {
            continue;
        }
        let mut name = local_name(&roots[cat], path, cat, &item.fingerprint);
        if cat != 0 {
            if let Some((s, e)) = db
                .get_kv(&format!("episode/{}", item.fingerprint))
                .ok()
                .flatten()
                .and_then(|v| serde_json::from_str::<(u32, u32)>(&v).ok())
            {
                name.season = Some(s);
                name.ep = Some(e);
                name.end = None;
            }
        }
        let group = all.entry(name.key.clone()).or_insert_with(|| Group {
            key: name.key.clone(),
            cat,
            title: name.title.clone(),
            year: name.year,
            files: vec![],
            added: 0,
        });
        group.added = group.added.max(item.created_at.timestamp_millis());

        group.files.push(Video {
            item,
            name,
            available,
        });
    }
    let mut out: Vec<_> = all.into_values().collect();
    for g in &mut out {
        g.files.sort_by(|a, b| {
            (
                a.name.season.unwrap_or(1),
                a.name.ep.unwrap_or(u32::MAX),
                &a.item.file_path,
            )
                .cmp(&(
                    b.name.season.unwrap_or(1),
                    b.name.ep.unwrap_or(u32::MAX),
                    &b.item.file_path,
                ))
        });
    }
    out.sort_by_cached_key(|g| g.title.to_lowercase());
    Ok(out)
}
pub struct Worker {
    pub tx: Sender<Roots>,
    pub rx: Receiver<Library>,
    stop: Arc<AtomicBool>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Worker {
    pub fn spawn(db: Arc<Database>, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, requests) = mpsc::channel::<Roots>();
        let (publish, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        std::thread::spawn(move || {
            let mut roots = Roots::default();
            let mut watch: [Option<ActiveWatcher>; 4] = Default::default();
            let mut due = [None; 4];
            let mut status: [String; 4] = Default::default();
            let mut check = Instant::now();
            let mut online = [false; 4];
            loop {
                let now = Instant::now();
                let mut refresh = false;
                match requests.recv_timeout(Duration::from_millis(450)) {
                    Ok(r) => {
                        roots = r;
                        watch = Default::default();
                        status = Default::default();
                        due = [Some(now); 4];
                        check = now;
                        refresh = true;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
                let inspect = Instant::now() >= check;
                if inspect {
                    check = Instant::now() + Duration::from_secs(12)
                }
                for i in 0..4 {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let root = &roots[i];
                    if root.as_os_str().is_empty() {
                        due[i] = None;
                        continue;
                    }
                    if inspect {
                        let up = root.is_dir();
                        if !up {
                            watch[i] = None;
                            due[i] = None;
                            if online[i] || status[i].is_empty() {
                                status[i] = "Folder unavailable • reconnect the drive".into();
                                refresh = true;
                            }
                        } else if watch[i].is_none() {
                            watch[i] = ActiveWatcher::new(FolderWatchConfig {
                                path: root.clone(),
                                ..Default::default()
                            })
                            .ok();
                            due[i] = Some(now);
                        }
                        online[i] = up;
                    }
                    if watch[i].as_ref().is_some_and(ActiveWatcher::dirty) && due[i].is_none() {
                        due[i] = Some(Instant::now() + Duration::from_millis(1200))
                    }
                    if due[i].is_some_and(|t| t <= Instant::now()) {
                        due[i] = None;
                        match scan_directory(
                            root,
                            &db,
                            cancel.clone(),
                            Arc::new(AtomicBool::new(false)),
                            |_| {},
                        ) {
                            Ok(p) => {
                                if p.pending > 0 || p.errors_count > 0 {
                                    due[i] = Some(
                                        Instant::now()
                                            + Duration::from_secs(if p.errors_count > 0 {
                                                30
                                            } else {
                                                5
                                            }),
                                    )
                                }
                                status[i] = if p.errors_count > 0 {
                                    format!("{} entries inaccessible", p.errors_count)
                                } else if p.pending > 0 {
                                    format!("Waiting for {} files to finish", p.pending)
                                } else if watch[i].is_none() {
                                    "Watching unavailable • retrying".into()
                                } else {
                                    "Watching for changes".into()
                                };
                            }
                            Err(e) => {
                                status[i] = e;
                                watch[i] = None;
                            }
                        }
                        refresh = true;
                    }
                }
                if refresh {
                    let groups = groups(&db, &roots).unwrap_or_else(|_| {
                        status[0] = "Could not read library".into();
                        vec![]
                    });
                    if publish
                        .send(Library {
                            groups,
                            status: status.clone(),
                        })
                        .is_err()
                    {
                        break;
                    }
                    wake();
                }
            }
        });
        Self { tx, rx, stop }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use valor_core::PlaybackPosition;
    fn write_file(p: &Path, b: u8) {
        fs::write(p, vec![b; 1024]).unwrap();
        fs::File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(10))
            .unwrap();
    }
    #[test]
    fn incremental_rename_duplicate_removal_and_resume() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Series");
        let folder = root.join("Our Sticky Love");
        fs::create_dir_all(&folder).unwrap();
        let mut r = Roots::default();
        r[2] = root.clone();
        let db = Database::open(dir.path().join("test.sqlite")).unwrap();
        let scan = || scan_directory(&root, &db, Default::default(), Default::default(), |_| {});
        let one = folder.join("EP1.mkv");
        write_file(&one, 1);
        write_file(&folder.join("EP2.mkv.part"), 2);
        write_file(&folder.join("sound.mp3"), 3);
        assert_eq!(scan().unwrap().files_new, 1);
        assert_eq!(scan().unwrap().files_skipped, 1);
        let fp = groups(&db, &r).unwrap()[0].files[0]
            .item
            .fingerprint
            .clone();
        db.save_playback_position(&PlaybackPosition {
            fingerprint: fp.clone(),
            position_secs: 42.,
            duration_secs: 125.,
            completed: false,
            updated_at: chrono::Utc::now(),
        })
        .unwrap();
        db.set_kv(&format!("episode/{fp}"), "[3,7]").unwrap();
        let renamed = folder.join("Episode 1.mkv");
        fs::rename(&one, &renamed).unwrap();
        // Download clients rename their .part file when writing is complete.
        // A companion marker must also hold back a pre-allocated target.
        write_file(&folder.join("EP2.mkv"), 2);
        assert_eq!(scan().unwrap().pending, 1);
        assert_eq!(groups(&db, &r).unwrap()[0].files.len(), 1);
        fs::remove_file(folder.join("EP2.mkv.part")).unwrap();
        write_file(&folder.join("copy.mkv"), 1);
        scan().unwrap();
        let list = groups(&db, &r).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].files.len(), 2);
        assert!(list[0]
            .files
            .iter()
            .any(|v| v.name.season == Some(3) && v.name.ep == Some(7)));
        assert_eq!(
            db.get_all_playback_positions().unwrap()[&fp].position_secs,
            42.
        );
        fs::remove_file(renamed).unwrap();
        fs::remove_file(folder.join("copy.mkv")).unwrap();
        scan().unwrap();
        assert_eq!(groups(&db, &r).unwrap()[0].files.len(), 1);
        fs::rename(&root, dir.path().join("Offline")).unwrap();
        assert!(scan().is_err());
        assert!(!groups(&db, &r).unwrap()[0].files[0].available);
    }
    #[test]
    fn watches_additions() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::in_memory().unwrap());
        let worker = Worker::spawn(db, || {});
        let mut roots = Roots::default();
        roots[1] = dir.path().to_path_buf();
        worker.tx.send(roots).unwrap();
        assert!(worker
            .rx
            .recv_timeout(Duration::from_secs(8))
            .unwrap()
            .groups
            .is_empty());
        let folder = dir.path().join("Show");
        fs::create_dir(&folder).unwrap();
        write_file(&folder.join("EP1.mp4"), 7);
        let library = worker.rx.recv_timeout(Duration::from_secs(12)).unwrap();
        assert_eq!(library.groups[0].title, "Show");
    }
}
