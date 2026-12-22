use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
    time::Duration,
};
#[derive(Debug, Clone)]
pub struct FolderWatchConfig {
    pub path: PathBuf,
    pub folder_type: String,
    pub ignore_globs: Vec<String>,
    pub debounce_stability_millis: u64,
}

impl Default for FolderWatchConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            folder_type: "Other".into(),
            ignore_globs: vec![
                "*.tmp".into(),
                "*.part".into(),
                "*.crdownload".into(),
                "*.!ut".into(),
                "*.aria2".into(),
                "*.~*".into(),
                "*.nfo".into(),
                "*.txt".into(),
                "*.sample.*".into(),
            ],
            debounce_stability_millis: 1000,
        }
    }
}

pub struct ActiveWatcher {
    _watcher: RecommendedWatcher,
    pub rx: Receiver<notify::Result<Event>>,
    pub config: FolderWatchConfig,
}

impl ActiveWatcher {
    pub fn new(config: FolderWatchConfig) -> Result<Self, notify::Error> {
        let (tx, rx) = channel();
        let mut watcher = RecommendedWatcher::new(
            move |res| {
                let _ = tx.send(res);
            },
            Config::default().with_poll_interval(Duration::from_millis(500)),
        )?;

        if config.path.exists() {
            watcher.watch(&config.path, RecursiveMode::Recursive)?;
        }

        Ok(Self {
            _watcher: watcher,
            rx,
            config,
        })
    }

    pub fn dirty(&self) -> bool {
        self.rx
            .try_iter()
            .filter(|ev| !matches!(ev,Ok(e) if e.kind.is_access()))
            .count()
            > 0
    }
}
