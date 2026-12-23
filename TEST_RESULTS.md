# Lunar 2.1.0 Windows x64 verification

[Windows run 51312108116](https://github.com/praxavvv-eng/Lunar/actions/runs/51312108116) built [b94adce](https://github.com/praxavvv-eng/Lunar/commit/b94adce991b58c59ca86f71957b45e8caa590d37). The 16-file redesign was applied to 97b7d7e and reverse-checked before packaging changes.

## Rebuilt from source on GitHub Actions

- Formatting, locked release build and Clippy completed. Four warnings remain, one deprecated rustls provider call, two deprecated egui scroll offsets and an unused crop helper.
- 39 workspace tests passed. The media test skipped in the normal run passed separately using a generated local MKV with two audio tracks and subtitles.
- Checked x64 imports, extracted installer payloads, standard installation, v1 migration with a preserved data marker, side-by-side installation and uninstallation on the hosted Windows runner.
- Verified the GitHub artifact digest and all three build checksums. The release uses the CI build for Lunar-Setup.exe and Lunar-Portable-x64.zip.

## Original Redesign installer

Lunar-Redesign-Setup.exe comes directly from the supplied setup ZIP. Its SHA-256 is `97031eea87605a115d4b0ee2b6d22e903b3338a5a7616652ac84edecdf141300`. The separately rebuilt Redesign setup was tested in CI and retained in the workflow artifact.

Static inspection found Lunar 2.1.0 x64 and all four Inter fonts from the supplied source. Both runtime DLLs and LICENSE match the CI package. Both Lunar.exe files report 2.1.0 and embed the four fonts. Their SHA-256 hashes differ, so binary reproducibility or exact correspondence to this source has not been established. The bundled README and third-party notices also differ. These checks do not certify the provenance or safety of the supplied installer.

## Scope

The original installer was inspected without launching it. No fresh on-device UI, fullscreen, startup latency or live TMDB checks were performed for this import. Earlier 2.0 results apply only to that release.
