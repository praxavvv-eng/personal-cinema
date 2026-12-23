# Lunar 2.1.0 for Windows

Objective — refine the existing Valor-based local library and player while keeping the scanner, folder-first matching, SQLite files, watch history, settings and Windows Credential Manager entry compatible with v1.0.0. No upstream re-import or storage move.

## Current release and next baseline

- v2.1.0 is published in praxavvv-eng/Lunar at b94adce. Resume from current main after checking git status -sb and git log -3. No pending upload or patch application.
- aed03d7 applied and reverse-checked the 16-file redesign on 97b7d7e. Preserve the new shell, Home, Settings, playback, valor-ui theme and Inter assets. Storage and scanner remain compatible.
- b94adce integrates both NSIS targets into packaging/build-windows.ps1. The release retains the supplied Lunar-Redesign-Setup.exe byte for byte. Standard setup and portable ZIP are CI builds. For future changes rebuild both installers from source.
- Windows run 51312108116 passed 39 workspace tests, one additional multitrack test, packaging, migration and removal. Five release asset hashes verified. See TEST_RESULTS.md for warnings and the limits of static checks. On-device UI and speed remain unmeasured for 2.1.

## Previous 2.0 milestones

- A · Baseline 99c41cf. Checkpoints d6369d2 and b39cefa introduced this log and the shared design system in valor-ui. Be Vietnam Pro, Lucide, #020202 background and #9466D6 default accent.
- B · 45bd7c9 introduced the Lunar shell, native Windows chrome, carousel and virtualized Home shelves. The final crescent and star mark is in assets/lunar.svg, cinema.png and cinema.ico.
- C · 39da96b and 3bb38d3 updated shell_app.rs, home.rs, settings.rs and metadata.rs. Added portrait grids, single synopsis, local episode mapping, underlined season selection and display metadata. 2f1ba59 hides the shelf scrollbar without disabling swipes.
- D · 2bed3d8 and 6985d32 updated playback.rs and valor-player. Centered transport, separate menus, temporary speed, seek feedback, subtitles and aspect controls. 01ccd3f fixed loading progress and repeating keys.
- E · d85f88b, 24a9e56 and e7529ec preserved same-item frames on resize and reduced redundant work. Windows borderless mode requests an extra compositor row outside the video viewport after a verified fullscreen freeze. Keep the persistent mpv context and GL callback ownership.
- F · 663caee added the v1 installer upgrade test. a30602f is the packaged source. Windows run 51221484028 passed 39 workspace tests and separate multitrack playback, formatting, build, Clippy with one rustls provider warning, x64 imports, upgrade and removal. Verified package digests, six portable files, both runtime DLLs and all nine icon sizes in the EXE and installer.

## Previous 2.0 release

Published v2.0.0 at a30602f with installer, portable ZIP, SHA256SUMS.txt and Test-Results.md. This documentation checkpoint follows the release tag. No pending packaging or upload work.

Live checks on 3bb38d3 covered Home, category, series, Settings, playback, fullscreen twice, auto-hide, menus and isolated seek feedback. One local resume estimated 1,371 ms. The last asset, scrollbar and input changes were checked through CI and package inspection. TMDB refresh timed out during the live test. Cached metadata and local playback worked. See the v2.0.0 release for those test results.

Keep user media, screenshots and credentials out of the repository.
