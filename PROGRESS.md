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

## Windows release checkpoint

Commit 44f0810 built successfully in [run 50982307984](https://github.com/praxavvv-eng/personal-cinema/actions/runs/50982307984). All 30 unit tests and the separate libmpv integration test passed. NSIS failed to resolve the relative executable path. Packaging now passes a fully qualified Windows root to NSIS, validates the staged files, and checks silent install, upgrade and uninstall on a disposable hosted runner. [Run 51005408495](https://github.com/praxavvv-eng/personal-cinema/actions/runs/51005408495) verified all three operations on 5a9c394. Pre-release inspection found a dependency on VCRUNTIME140.dll. The next build links the runtime statically and checks x64 imports in both binaries. It also covers close/reopen with a paused playback snapshot and runs the existing database integration suite. Use the newest successful runtime-checked build for distribution.

The player now uses local buffering limits from initialization, reports local file errors and defers single-click pause until a fullscreen double-click can be ruled out. The packaged libmpv PE also imports vulkan-1.dll. Include the pinned LunarG x64 loader and license in the installer and portable package. Validate all three binaries and six installed files before tagging.
