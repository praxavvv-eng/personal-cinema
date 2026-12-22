# Personal Cinema for Windows

Personal Cinema 1.0 is a local movie and series player for Windows x64, based on [Valor v1.1.0](https://github.com/harsheye/valor/tree/b74fb58be82c15fbc25127cddcc927be4bc51acf). The private repository is independent of upstream. The original MIT license and copyright are in LICENSE. Component licenses accompany the executable.

## Start watching

Run PersonalCinema-Setup.exe to install for your Windows account, or extract the entire portable ZIP into a folder and run PersonalCinema.exe. Keep libmpv-2.dll and vulkan-1.dll beside it. The Windows x64 build links the Microsoft C runtime statically. Both packages use the same per-user library. These builds are unsigned. Windows may show an unfamiliar publisher warning.

Open Settings and choose a separate local root for each category you use. Keep one series per folder. Either of these layouts works.

    K-Dramas\Our Sticky Love\EP1.mkv
    Web Series\Show Name (2025)\Season 2\Episode 01.mkv
    Movies\Collection\Film Name (2020).mp4

Allow a few seconds after a copy finishes. Check folders now retries a scan. Disconnect removes the root from the view and leaves files intact. For reconnecting drives, wait for automatic detection or use Check folders now. Keep the same drive letter.

For optional online details, save your own TMDB v3 API key or v4 read token in Settings. Windows Credential Manager stores it under PersonalCinema/TMDB. Clear the field and save to remove it. Title searches send cleaned titles to TMDB. Posters and episode stills come from TMDB. The app never uploads video files. This product uses the TMDB API but is not endorsed or certified by TMDB.

Open a poster. Choose Match on TMDB or Change match to correct a title for the whole series folder. Use Map on an episode to specify a season and episode, including season 0 for specials. Flat, ambiguous seasons stay unassigned until confirmed. For multi-season anime with absolute numbers, check the episode against TMDB before mapping. A multi-episode file plays as a single video. Local playback and resume work without a key.

## Player

Tap Space to pause or play. Hold Space for 2× and release to restore the prior speed. Left and Right seek ten seconds. Up and Down adjust volume. M mutes. N and P change episode. F, F11 or double click toggles fullscreen. Esc exits fullscreen, then returns to the library. Tracks selects audio and embedded or external subtitles.

## Local data

Settings, SQLite data and cached artwork live in %LOCALAPPDATA%\Personal Cinema. Uninstalling keeps this data. The installer uses %LOCALAPPDATA%\Programs\Personal Cinema. Files are referenced in their original location. The portable edition shares the same settings and user data as the installed edition.

## Build from source

Use Windows x64, Visual Studio Build Tools with Desktop development with C++ and a Windows SDK, Rust stable MSVC with rustfmt and Clippy, PowerShell 7, 7-Zip on PATH and NSIS 3. The optional multitrack test uses Python with imageio-ffmpeg 0.6.0 in the test environment only. Run from the repository root.

    ./download-mpv.ps1
    $env:Path="$PWD\libmpv;$env:Path"
    cargo fmt --all -- --check
    cargo build --release --locked --workspace
    cargo test --release --locked --workspace --tests --no-fail-fast
    ./packaging/test-media.ps1
    cargo clippy --release --locked --workspace --all-targets --no-deps
    ./packaging/build-windows.ps1

The build script verifies the pinned libmpv and LunarG archives. Packages and hashes appear in dist. GitHub Actions builds main on Windows. To follow upstream in another clone, use these commands.

    git remote add upstream https://github.com/harsheye/valor.git
    git remote set-url --push upstream DISABLED
    git fetch upstream rust

See PROGRESS.md for the import checkpoint. The executable retains the Valor workspace, original media library database and scanner, libmpv service, seek worker and OpenGL surface. Personal Cinema uses a single egui interface and intentionally excludes upstream streaming and server integrations.
