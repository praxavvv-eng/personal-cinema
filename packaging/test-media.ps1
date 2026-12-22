$ErrorActionPreference='Stop'
python -m pip install -q imageio-ffmpeg==0.6.0
if ($LASTEXITCODE) { throw 'Cannot prepare test encoder' }
$encoder = python -c "import imageio_ffmpeg as f; print(f.get_ffmpeg_exe())"
$env:CINEMA_TEST_DIR="$PWD\target\test-media"
New-Item -ItemType Directory "$env:CINEMA_TEST_DIR\extra" -Force | Out-Null
@"
1
00:00:00,500 --> 00:00:10,000
Personal Cinema playback test
"@ | Set-Content "$env:CINEMA_TEST_DIR\extra\sub.srt" -Encoding utf8
& $encoder -loglevel error -y -f lavfi -i testsrc2=size=160x90:rate=24 -f lavfi -i sine=frequency=440 -f lavfi -i sine=frequency=660 -i "$env:CINEMA_TEST_DIR\extra\sub.srt" -t 15 -map 0:v -map 1:a -map 2:a -map 3:s -c:v mpeg4 -c:a aac -c:s srt "$env:CINEMA_TEST_DIR\EP1.mkv"
if ($LASTEXITCODE) {throw 'Fixture generation failed'}
Copy-Item "$env:CINEMA_TEST_DIR\EP1.mkv" "$env:CINEMA_TEST_DIR\EP2.mkv" -Force
cargo test --release --locked -p valor-player offline_tracks_seek_and_advance -- --ignored --nocapture
if ($LASTEXITCODE) {throw 'Offline playback test failed'}
