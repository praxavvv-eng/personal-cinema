# Personal Cinema

- Upstream is [harsheye/valor](https://github.com/harsheye/valor), default branch `rust`. Stable release [v1.1.0](https://github.com/harsheye/valor/releases/tag/v1.1.0) at `b74fb58be82c15fbc25127cddcc927be4bc51acf`. MIT copyright 2026 harsheye.
- Imported native workspace, assets and packaging in e608227. Upstream binaries, runtime DB, skeleton, and unrelated workflows excluded. Local upstream remote is fetch-only.
- [Original Windows verification](https://github.com/praxavvv-eng/personal-cinema/actions/runs/50976202571) uses the exact upstream commit with Windows x64 MSVC.
- Target is an isolated Windows build retaining Valor’s eframe/Glow shell, libmpv service and framebuffer, SQLite schema, fingerprinting, scanner, watcher and TMDB data flow. The private default branch is `main`.

- Original Windows build passed. Removed casting, servers, network cache, remote transports, music and multi-skin modules. Scanner and watcher share the same video ingestion path.
- Added shared folder grouping and number parsing, named root watchers, offline reconciliation, sticky TMDB choices, episode mapping, season fetches, Windows Credential Manager, cached images and regression tests. Windows library tests in progress.
- Connected unified egui navigation, settings, artwork, matching, series pages, progress, track controls and the original GL video surface. The first component build flagged an obsolete history-thumbnail filter. Removed that filter.
- Added real libmpv null-output integration checks for offline multitrack seek, resume and automatic advancement. Added egui resize and scaling coverage and a persistent three-episode folder test. Project-local Rust 1.100.1 runs formatting and resolves Cargo.lock. Windows Actions performs MSVC compilation, tests, Clippy and packaging.
- Windows x64 build, headless UI, metadata, watcher, real multitrack test and Clippy passed in run 50981211547. The move test left an incomplete marker in place. It now tests both the deferred and stable states. CI on main is the source of final packaging results.
