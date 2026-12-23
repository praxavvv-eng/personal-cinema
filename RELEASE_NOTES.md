# Lunar 2.0.0 for Windows x64

Lunar is the new name for Personal Cinema. Look for the violet crescent and single star on the app and installer. It opens your current library, matches, history, playback positions and TMDB credential in place.

- Browse local titles with a rotating backdrop, Continue Watching, Recently Added, category shelves and portrait grids. Detail pages keep one synopsis and show episode artwork, watch progress and season navigation for indexed files. Swipe Home shelves without a visible scrollbar. Cards no longer add duplicate text popups or colored borders on hover.
- Change the violet accent, seek interval, subtitle styling, preferred languages, speed, video sizing and control timeout in Settings.
- Tap Space to play or pause, hold it for temporary 2× speed, use the arrow keys to seek or change volume, and press F for fullscreen. Playback controls sit in the center below the timeline. Audio and subtitles have separate menus with language names and track details.
- The player reuses its video surface, retains the same title’s frame during resizing and skips redundant setup work. Settings > About shows an estimate of time to the first nonblack picture when available.

## Install or upgrade

Close Personal Cinema and run **Lunar-Setup.exe**. For portable use, extract **Lunar-Portable-x64.zip** completely before starting **Lunar.exe**. Keep both DLLs in that directory. The portable and installed versions share the same per-user library. Windows may show an unknown publisher warning for these unsigned builds. SHA256SUMS.txt lists both package hashes.

Online artwork and metadata depend on your TMDB configuration and availability. Offline titles remain playable from connected drives. Native resolution mode may crop oversized video. Startup time depends on the file, storage, decoder and display. See Test-Results.md for verification scope.

Built on [Valor](https://github.com/harsheye/valor) with libmpv, Be Vietnam Pro and Lucide. See LICENSE and ThirdParty.txt. This product uses the TMDB API but is not endorsed or certified by TMDB.
