# Personal Cinema

## Release checkpoint

- [v1.0.0](https://github.com/praxavvv-eng/personal-cinema/releases/tag/v1.0.0) is the Windows x64 release from `1c9b3c895f67127d0be69a488f804d1cabb01b1d` on the private default branch `main`. Use the tag to reproduce the published EXE. The follow-up commit records verification only.
- [Windows run 51009640299](https://github.com/praxavvv-eng/personal-cinema/actions/runs/51009640299) passed formatting, release compilation, 30 unit tests, three database integration tests, the separate multitrack libmpv test and Clippy. The runner verified the native imports, six staged files, NSIS installation, same-version upgrade and uninstall. The release assets matched the local SHA-256 hashes.
- See [Test Results](TEST_RESULTS.md) for measured timings, the remaining Rustls deprecation warning, and the boundary between headless and physical checks. See [Release Notes](RELEASE_NOTES.md) for first use, limitations and controls.

## Source and milestones

- Baseline [harsheye/valor](https://github.com/harsheye/valor) default branch `rust`, stable [v1.1.0](https://github.com/harsheye/valor/releases/tag/v1.1.0), commit `b74fb58be82c15fbc25127cddcc927be4bc51acf`. [Original Windows build](https://github.com/praxavvv-eng/personal-cinema/actions/runs/50976202571) passed before customization. Import e608227 keeps the original MIT notice and excludes upstream binaries and runtime data. The local upstream remote is fetch-only.
- a2c36de separated the local playback, scanner and GL shell from streaming, servers, music, sharing, casting and alternate skins. 7a99b52 added folder grouping, incremental synchronization, persistent TMDB choices, episode mapping, artwork and Windows Credential Manager. fffa497 connected the unified egui library, player and per-user package.
- The interrupted build at 44f0810 passed 31 tests, then failed on NSIS paths. 5a9c394 fixed absolute payload paths and added installer lifecycle checks. 5ac9285 statically linked the Microsoft runtime, verified imports and added restart and database coverage. bc7209d fixed fullscreen double-click and local playback defaults. 1c9b3c8 added the pinned Vulkan loader and its license.

## Windows desktop check

The extracted release opened on the laptop after publication. Home, Settings, category selectors, TMDB field, Search, maximization and restore were verified. No media folders or credentials were entered by the tester. The application was left running for the user.

## Future verification

No source or packaging task is pending for this release. A live TMDB key is still needed to check online results. See the test report for display, audio and physical drive checks. Keep credentials in the app's Settings. Never include local media, credentials, caches or binaries in Git.
