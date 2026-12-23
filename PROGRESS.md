# Lunar 2.0 Windows upgrade

Objective: cinematic library first, then a low-distraction player, measured rendering fixes and one verified release. Resume with git status -sb and git log -3. Each entry below is included in its named Git checkpoint. Latest entry supersedes older next actions.

- A · baseline 99c41cf, clean and equal to origin/main. v1.0.0 passed 34 Windows tests in run 51009640299. Preserve SQLite and Credential Manager names, scanner, matching, history and mpv GL ownership. References guide the full-width artwork, compact icon rail, landscape shelves, portrait grids and low contrast chrome. Near black, violet and Be Vietnam Pro. Existing player probes every path on Play, sets network-like cache waits, and drops the last GL frame when dimensions change. No measured startup baseline yet. Existing texture uploader guards one pass per frame.
- Next A define shared tokens, fonts and controls in valor-ui. B branding, native shell, Home. C details, categories, metadata and preferences. D overlay and input. E playback and library performance. F Windows tests, visual inspection, packaging, notes and v2.0.0 release. Preserve v1.0.0 release. No v2 checks yet.

- A complete · UI tokens and custom typography, icon glyphs, gradients, focus and action controls in valor-ui. Bundled licensed Be Vietnam Pro and Lucide. Formatting checked, compilation deferred to Windows. Next B shell, identity, carousel and shelves.

- B · Lunar 2 branding, logo, installer identity with existing path, native chrome, compact rail, real backdrop hero and visible horizontal shelves in shell_app/home.rs. fmt and locked metadata pass. Windows build pending. Next C replace category grid, details and settings, extend cached metadata.

- C · shell_app.rs and settings.rs now use a visible-range poster grid, search, season tabs, episode tiles and preference sections. metadata.rs requests credits and logos with details. Added v1 cache decoding and preference restart tests, expanded layout coverage. Scanner unchanged. GitHub reports public origin, retain existing visibility. Next D connect overlay and mpv settings.

- D · B passed Windows run 51024306777. playback.rs and valor-player service now support a compact gradient overlay, isolated feedback, auto-hide controls, hold release, track menus, subtitle scale, outline and video sizing. Added null-output mpv property and overlay tests. Formatted, awaiting Windows validation. Next E inspect startup/GL lifetime, remove blocking path probes and retain frames during resize.

- E · Fixed D run 51091953964 compile error on sibling visibility of home::rebuild. service.rs removes unused meter, device enumeration and repeated video-output changes on load, keeps hardware decoding and bounded readahead without initial cache wait. New FBO retains matching frame during resize. Playback queues use watcher availability. Texture decode caps. Next F run Windows suite, verify visual screens and package branded upgrade. No measured latency claim.

- E validated at d85f88b in Windows run 51092676874 (35 workspace + 1 multitrack, install/reinstall/removal). Added bounded first-picture timing to About, prior-token guard and hover fix. Next verify these in F with renamed binaries.

- F · Lunar.exe, NSIS, README and build-windows.ps1 now test the pinned v1 installer and data preservation. Next verify Windows job, download and check digests, inspect UI and playback, document limitations and publish v2.0.0 only if gates pass.

- F · 663caee Windows run 51093798690 passed 36 workspace tests and separate libmpv multitrack, Clippy with warnings, x64 imports, NSIS v1 upgrade/reinstall/uninstall and data marker checks. Next verify local hashes, observe actual application, fix any defects before publishing. No release yet.
- F · Downloaded 51093798690 into outputs/Lunar-v2.0.0, verified outer digest, SHA256SUMS, extracted content, version and architecture. Launch confirmation pending for this build. Next inspect Home, category, detail, Settings, player, fullscreen and About startup estimate. No user content in release assets.

- F · Actual Home, category and series captures on 663caee showed cached content, direct play and windowed pause. User confirmed frozen/smaller fullscreen. Center the launch window, shorten poster metadata, keep borderless WGL composed with one extra row outside the mpv viewport. Preserve cached episodes on partial TMDB refresh (API timed out). Next rerun CI and retest live before publishing.

- F follow-up · User reported cramped transport icons, poor spacing and basic popups after testing 663caee. e7529ec build in progress. Next split controls into volume, centered transport and right-hand options, redesign all player popups and validate on Windows before release.

- F · playback.rs centers transport between independent volume and options groups, puts timestamps on the timeline, adds four anchored menus, readable track names, checkmarks and larger hit areas. Added track label regression test and updated README. Next validate latest CI and actual playback including fullscreen on laptop.

- F · Removed poster hover borders, title and episode tooltip boxes, duplicate About and adjacent season pill. Reflowed the full synopsis under the title. Gave single seasons a separate right-aligned count and multi-season shows underlined tabs. Expanded layout tests to laptop sizes. e7529ec Windows job passed, superseded before download. Next CI and combined visual retest.

- F · Home swipe screenshot showed the native horizontal scrollbar across the row. Set all Home shelves to AlwaysHidden; scrolling, chevrons and per-title progress remain separate. Next verify 3bb38d3 playback before combining any more fixes and rebuilding.

- F · 3bb38d3 passed Windows run 51098665611 (37 workspace + 1 media). Added a rendered scroll regression test for 210 px offset with no thumb, isolated to horizontal Home shelves. Next run combined verification, physical fullscreen and menu retest, then release.

- F · Live 3bb38d3 retest passed Home, category, season detail, Settings, windowed video and two fullscreen entries with native restore. Full image advanced, controls hid, isolated −10s and separate audio/subtitle/speed/size menus confirmed. About estimated 1371 ms on one local resume. TMDB API timed out, cached images and playback worked. Saw loading seek flash; suppress pending transport, guard unknown duration and ignore repeats on toggle keys. Next final CI, verify packages and publish.
- F · 01ccd3f Windows run 51101296415 passed 39 workspace + 1 media including the hidden Home scrollbar and resume timeline checks. Final request is logo only. Replace crescent/play with minimal Lunar mark across app and installer, run standard CI once, verify hashes and publish.
- F · Minimal crescent and starlight vector in assets/lunar.svg, PNG, multi-resolution ICO and NSIS side artwork. One shared texture in rail, About and fallback. TMDB credit stays separate. Next verify Windows package and upload v2.0.0.
