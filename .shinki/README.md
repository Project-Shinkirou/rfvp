# RFVP native core CI

The producer is `shinki-emu-rfvp` with `dynamic-plugin-export`, built from this fork's workspace and lockfile. The [source identity](source.json) records `fix/sakura-font` at the migration base and upstream RFVP tag `0.7.0`. The migration preserves the fork's glyph selection and bundled files; the Sakura patch's `font/HanaMinA.ttf` remains a game-side input. CI does not fetch the font, patch, or game.

| Mode | Rust target | Native runner |
| --- | --- | --- |
| Standalone | `x86_64-pc-windows-msvc` | Windows Server 2022 / VS 2022 x64 |
| Standalone | `x86_64-unknown-linux-gnu` | Ubuntu 24.04 x64 |
| Standalone | `aarch64-apple-darwin` | macOS 15 arm64 / Xcode |
| Standalone | `x86_64-apple-darwin` | macOS 15 Intel / Xcode |
| Standalone | `aarch64-linux-android`, `x86_64-linux-android` | Ubuntu 24.04 x64 / Android NDK |
| Signed input | `aarch64-apple-ios`, `aarch64-apple-ios-sim` | macOS 15 arm64 / Xcode iPhoneOS and simulator SDKs |
| Signed input | `x86_64-apple-ios` | macOS 15 Intel / Xcode simulator SDK |

Python 3.11+, rustup, and Git are required. The producer selects Rust 1.99.1. CoreKit builds libass 0.17.5 and its native dependencies from the pinned vcpkg manifest; the Cargo build reports the actual native files and notices. On Windows use the VS x64 C++ tools, Windows SDK, and x64 Visual C++ redistributables. The libass triplet uses the MD CRT and ships the dynamically linked FriBidi alongside the core when staged. On Apple hosts use Xcode, CMake, Ninja, and pkg-config; the deployment targets are macOS 13 and iOS 16. The iOS cdylib's fixed install name is `@rpath/rfvp.framework/rfvp`. It is linked in the adapter crate and staged unsigned for composition.

On Linux install the development packages in [`LINUX_PACKAGES`](core-ci.py) for ALSA, GLib, GStreamer, and the windowing build. The standalone core uses the distro's ALSA/GStreamer stack; the GStreamer base/good/bad and libav plugins must be available at runtime (notably `h264parse` and `avdec_h264`). CI checks the elements RFVP actually requests. Android uses the native MediaCodec/Oboe paths instead. Its NDK must be `30.0.16248370` under `$ANDROID_HOME/ndk`, with Clang and vcpkg both targeting API 28. The Android SDK installer requires a JDK; this core does not build a Java/AAR or own an Activity. The host must pass its `JavaVM*` and JNI global `Application` reference through `shinki.emu.android_context` v1 before core initialization. `libc++_shared.so` comes from the pinned NDK via the runtime closure, not from the host build directory.

To prepare, run adapter regressions, and capture the one successful Cargo build stream:

```sh
python .shinki/core-ci.py --target x86_64-unknown-linux-gnu --mode standalone --out ../rfvp-build-input
```

The **ShinkiEMU RFVP core** workflow normally builds and verifies the real native and license closure without creating a release identity. A manual dispatch can narrow to one Rust target. To stage a standalone ZIP or an unsigned iOS input, dispatch on the reviewed adapter branch and specify a tracked attribution JSON containing `adapter_branch`, `upstream_identity` (exactly the object in `source.json`), and the release owner's reviewed `release_sequence`. `source.json` records provenance only; it is not a staging attribution or a sequence allocation. The reusable CoreKit workflow verifies staged bytes and does not upload public artifacts.

See the adapter's [third-party notices](../crates/shinki-emu-rfvp/THIRD_PARTY_NOTICES.md) for native-code, font, and decoder licensing. This CI migration does not approve redistribution of those materials.
