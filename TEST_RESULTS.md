# Personal Cinema 1.0.0 for Windows x64

[Windows build and test log](https://github.com/praxavvv-eng/personal-cinema/actions/runs/51009640299) · [Release source](https://github.com/praxavvv-eng/personal-cinema/commit/1c9b3c895f67127d0be69a488f804d1cabb01b1d) · [Build instructions](https://github.com/praxavvv-eng/personal-cinema/blob/1c9b3c895f67127d0be69a488f804d1cabb01b1d/README.md#build-from-source)

**34 tests passed** on the Windows 2025 x64 GitHub runner at `1c9b3c895f67127d0be69a488f804d1cabb01b1d`. The private repository runs this workflow on its default branch, `main`.

## Automated checks

| Area | Result |
| --- | --- |
| Toolchain | Workspace formatting, locked optimized MSVC build and Clippy for all workspace targets passed. One warning remains for deprecated rustls::ClientConfig::builder in the metadata client. |
| Library | Real filesystem watcher, recursive discovery, unchanged-file skip, rename, playback position, duplicate copies, temporary files and markers, removal, unavailable folder and persistent episode override passed in temporary folders. |
| Folder matching | One TV search served EP1 through EP3 of Our Sticky Love. EP4 reused the identity without another search. Tests covered remakes, year-based movie matching, numbering, a manual series correction across restart, episode remapping and simulated metadata failure. Responses were deterministic test fixtures. |
| Database | Three integration tests covered FTS5 triggers, a 20,000-item search workload, concurrent SQLite readers and a writer, and analysis queue recovery. |
| Library UI | Headless egui produced draw primitives with finite clipping rectangles on all seven navigation pages and a series detail page. Logical sizes were 680 × 475, 1100 × 720 and 900 × 540 at 100%, 150% and 200% scale respectively. |
| Restart | The application shutdown handler persisted a simulated paused snapshot at 81.25 seconds. A new application instance opened the same library, selected the same episode and recovered the position. |
| Playback | A separate test loaded a generated 15-second MKV in real libmpv with null audio and video outputs. It resumed, paused, sought to 6 seconds within 0.4 seconds of decoder time, changed audio, turned subtitles off, selected an external subtitle file and switched back to embedded subtitles, then advanced automatically and rejected a stale command. The fixture test is skipped in the general suite and explicitly run after creating media. |
| Packaging | The runner checked x64 imports and the app-local DLLs, extracted the NSIS installer, compared payload hashes, silently installed it, installed the same build over itself, verified all six files on both passes and uninstalled it. |
| Download | The workflow artifact matched its GitHub SHA-256 digest. Both package hashes matched SHA256SUMS.txt. Independent local PE inspection verified the three x64 binaries and checked imports against the package and Windows system libraries. |

## Measured scope

The [unchanged Valor build](https://github.com/praxavvv-eng/personal-cinema/actions/runs/50976202571) succeeded on Windows x64 for v1.1.0, commit `b74fb58be82c15fbc25127cddcc927be4bc51acf`. The workspace went from eight crates to five. Cargo.lock went from 549 to 461 package entries, including build and target-specific packages. The six timed queries against 20,000 synthetic records took 5.18 to 10.18 ms on this runner. These timings measure SQLite search in isolation. The concurrent test recorded 594 writes and 3,665 reads. The baseline was a development build. There is no like-for-like startup, memory, idle CPU or playback benchmark.

## Package integrity

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| PersonalCinema-Setup.exe | 42,742,337 | `647235cc420ab3da2b8ea5cb61ab8a5d39704cb3f5ee60befc5bec390f40aa4d` |
| PersonalCinema-Portable-x64.zip | 59,438,409 | `db3d169789575653c3f4f4385917c08ed2d9716a46d6d5d802fd292d2dc77c04` |
| PersonalCinema.exe | 17,682,432 | `51ac88397f74b1236446e1679c5f8ecb5f5fb63e39ec334703be7e9a49d6ef44` |
| libmpv-2.dll | 124,734,464 | `c57e4f3af60b543a2da1ce90d73ac5d982338a78df7910d8c2f75f34c033311d` |
| vulkan-1.dll | 1,657,784 | `9498883131ff5cf0519700bdcda52713c917b2355cc277af8fade5fd2fe45969` |

GitHub reported that checkout and artifact upload used its Node 24 compatibility mode for actions targeting Node 20. This affects CI maintenance only.

The outer Actions archive SHA-256 is `a30b46524612ed84d47a72b27c6f277668a246c0dc6f655839bba655579907da`. The NSIS bootstrapper carries the x64 application. Personal Cinema and its installer are unsigned.

## Windows desktop verification after publication

The verified portable build opened on the laptop. Home rendered and Choose folders opened Settings. The Movies, Web Series, K-Dramas and Anime selectors, TMDB credential field and attribution were visible. The window maximized and restored successfully. Search opened and the Windows folder picker appeared in Settings. No media path or credential was entered by the tester. The desktop check used the extracted application. The installer lifecycle was tested on the hosted Windows runner.

## Remaining checks

Visible playback, audio output, subtitle rendering, hardware decoding and fallback, fullscreen playback transitions, and mixed-DPI monitor movement still require a physical playback session. Automated playback used real libmpv with null outputs.

No live TMDB credential was supplied for testing. Authentication, remote artwork delivery, saving a real key in Windows Credential Manager and physical USB drive reconnection remain unverified. The automated folder test simulated disconnection by moving the root directory.
