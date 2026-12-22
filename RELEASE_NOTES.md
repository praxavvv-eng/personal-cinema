# Personal Cinema 1.0.0

Windows x64 • Private build • Based on [Valor v1.1.0](https://github.com/harsheye/valor/tree/b74fb58be82c15fbc25127cddcc927be4bc51acf)

## Getting started

1. Run **PersonalCinema-Setup.exe** for a per-user installation, or extract **PersonalCinema-Portable-x64.zip** and launch **PersonalCinema.exe** beside **libmpv-2.dll** and **vulkan-1.dll**. The EXE links the MSVC runtime statically. The bundled [Vulkan loader](https://vulkan.lunarg.com/doc/view/latest/windows/LoaderApplicationInterface.html) is a libmpv dependency. The app uses OpenGL, so keep your graphics driver up to date. Both versions are unsigned.
2. Open **Settings** and choose separate folders for Movies, Web Series, K-Dramas and Anime. Adding a root starts an incremental scan. The app watches connected folders while running.
3. Optionally save a TMDB v3 API key or v4 read token. Windows Credential Manager stores it under `PersonalCinema/TMDB`. Clear the field and save to remove it. No API key is included.
4. Put episodes in a folder named after the show. For example, `K-Dramas\Our Sticky Love\EP1.mkv` and `K-Dramas\Our Sticky Love\EP2.mkv` share one series match. Use `Show\Season 2\EP1.mkv` for another season.
5. Open a title and select **Play**. Use **Change match** or **Match on TMDB** to choose the right version for a folder. **Map** overrides one episode. Season 0 represents specials.

## Changes from Valor

- One dark egui library with local search, Continue Watching, Recently Added, four categories and Settings.
- A shared incremental scan path for startup and watcher updates. Playback progress follows a file fingerprint across recognizable moves. Disconnected drives keep their library records.
- Folder-based TV matching, saved series IDs, poster and backdrop cache, episode details and thumbnails. Movie matches use titles and release years.
- Native libmpv playback and the original OpenGL surface with exact seeking, previous and next episode, automatic advance, subtitles, audio track selection and saved per-series preferences.
- Removed the cloud, casting, music, remote streaming, sharing and alternate skin interfaces. The optional TMDB integration retrieves metadata and artwork.

## Player shortcuts

| Key | Action |
| --- | --- |
| Space | Tap for play or pause, hold for 2× |
| Left / Right | Seek ten seconds |
| Up / Down / M | Adjust volume or mute |
| P / N | Previous or next item |
| F / F11 / double-click | Toggle fullscreen |
| Esc | Leave fullscreen or return to the library |

## Limits and local data

- The installer uses `%LOCALAPPDATA%\Programs\Personal Cinema`. Both editions share `%LOCALAPPDATA%\Personal Cinema`. Uninstalling preserves the library. The portable ZIP carries program files only. Your settings stay in your Windows account.
- Exact title matches can still require review. Flat numbering stays unassigned when the season cannot be inferred safely. Use Map for absolute anime numbering. A multi-episode video has one playback timeline and uses the first episode's description.
- Renames preserve progress when the fingerprint stays the same. Edits and re-encodes may change it. Concurrent identical copies share an entry. Incomplete download detection relies on file handles, timestamps, extension and common sidecar conventions.
- No signing certificate or TMDB credentials were supplied. Windows may show an unknown publisher notice. See the test results for the scope of verification.
- This product uses the TMDB API but is not endorsed or certified by TMDB. The [attribution requirements](https://developer.themoviedb.org/docs/faq) apply to TMDB data and artwork. See the included LICENSE and ThirdParty.txt before redistributing any component.
