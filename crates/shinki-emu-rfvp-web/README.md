# RFVP on the Manager Worker

The browser uses the existing host-session VM, SoftRaster and SoftAudioMixer.
The game remains on the browser file grant. The adapter streams pack ranges,
uses the game default.ttf or Manager font, and routes save/ through the Manager
overlay. The Worker supplies elapsed time and pulls 48 kHz stereo PCM. The
Vorbis decoder uses lewton. The adapter reuses the MPL-2.0 CoreKit bridge
from Project-Shinkirou/ethornell-rs 18c7f901e9f05a5719c04bfe1a48f3470d662d24.
The native GPU renderer, video backends, captions and asset upscaling are not
part of this CPU Web target. No Worker threads or cross-origin isolation are
required. No in-game save round trip or full route has been verified.

Release 0.7.0-shinki-8 uses upstream 1f0c2795f26e3a7d705980f7de2a8891a513281c
which contains 0.7.0 (99435f22e94eaec27c0c1b9f22cc2a6b1910d7d1).
Use the locked build in .github/workflows/rfvp-web.yml, then verify the staged
ZIP with the actual Manager Worker, root HCB and BIN files and a local font.

    python crates/shinki-emu-rfvp-web/smoke.py MANAGER PKG GAME OUTPUT --archive STAGED_ZIP --font TTF --audio-device nullaudiodevice

The null sink requests timed stereo buffers and never opens a device. The
test checks a frame lease, nonzero PCM, input, pause/resume and close.
Run node crates/shinki-emu-rfvp-web/test.mjs to exercise storage bounds.
