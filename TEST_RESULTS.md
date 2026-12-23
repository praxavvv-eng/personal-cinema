# Lunar 2.0.0 verification

[Windows x64 workflow](https://github.com/praxavvv-eng/personal-cinema/actions/runs/51221484028) for `a30602f`.

## Automated coverage

- Formatting, locked release build, 39 passing workspace tests and one separately executed media test on Windows. Clippy passed with a rustls provider deprecation.
- Folder-first matching, manual rematch persistence, new seasons, generic episode names, file additions, renames, removals and history recovery. An SQLite test exercises full-text search with 20,000 records. This measures database behavior only.
- Cached episode fallback during a failed season refresh, old metadata decoding, logo and cast parsing, saved preferences, and shutdown/reopen with an 81.25 second playback checkpoint. egui layout checks cover navigation, detail and Settings at 1×, 1.25×, 1.5× and 2× scales including 1366×768 and 1920×1080 layouts. These checks exercise tessellation and finite clipping rectangles. A separate test verifies that a horizontal shelf can hold a nonzero swipe offset without painting a scrollbar.
- A separate offline libmpv test uses generated multitrack video with null output. It checks resume, pause, exact seek, audio selection, subtitle disable, embedded and external tracks, text scaling, Fit, Fill, Original, queue advancement and rejection of a stale seek. Overlay logic covers hidden controls during seeking and visibility on hover, menus and dragging.
- Packaging checks cover x64 imports, runtime DLLs, archive contents and hashes. A disposable runner installs the published v1.0.0 package, upgrades it, reinstalls Lunar, compares six installed files, then uninstalls and checks the data marker.
- Local verification matched the GitHub Actions archive digest, both SHA-256 package hashes and all six portable files. Lunar.exe and both DLLs have x64 PE headers. The app resource reports Lunar 2.0.0.

## Visual checks

On the Windows laptop, candidate 3bb38d3 displayed Home, a populated category, series details, local episode thumbnails, Settings, and windowed video. Two fullscreen transitions showed the full picture after an earlier candidate froze. Video advanced with the overlay hidden. A keyboard seek displayed only a temporary ten-second indicator. The audio, subtitle, speed and video-size menus were inspected in fullscreen. The app returned to the same detail page and closed normally.

One local resume measured 1,371 ms to the first nonblack picture using the app timer. This is a single observation. The final package adds the hidden shelf scrollbar, a loading-state timeline fix, key-repeat handling and revised branding. The final binary was checked through CI and package inspection without another manual playback session.

## Limits

The first-picture estimate samples the center of a fresh OpenGL frame and records elapsed time on the next UI pass. Black frames and scheduling can raise the result. There is no controlled v1 latency or CPU/GPU memory baseline. Results depend on the display driver, codec, storage and subtitle format.

Live TMDB refresh timed out on the test connection. Cached posters, backdrops, episode data and local playback remained available. Live title-logo and cast downloads, system cursor hiding, long-key holds across focus changes, rapid episode switching and multiple GPU or monitor configurations were not independently verified on hardware. The packages are unsigned.
