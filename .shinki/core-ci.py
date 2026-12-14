#!/usr/bin/env python3
"""Prepare and build the fork's actual Shinki ABI adapter."""

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST = "1.99.1"
PACKAGE = "shinki-emu-rfvp"
FEATURE = "dynamic-plugin-export"
NDK = "30.0.16248370"
ANDROID_API = 28
ROWS = {
    "x86_64-pc-windows-msvc": ("windows-2022", "standalone"),
    "x86_64-unknown-linux-gnu": ("ubuntu-24.04", "standalone"),
    "aarch64-apple-darwin": ("macos-15", "standalone"),
    "x86_64-apple-darwin": ("macos-15-intel", "standalone"),
    "aarch64-linux-android": ("ubuntu-24.04", "standalone"),
    "x86_64-linux-android": ("ubuntu-24.04", "standalone"),
    "aarch64-apple-ios": ("macos-15", "signed-input"),
    "aarch64-apple-ios-sim": ("macos-15", "signed-input"),
    "x86_64-apple-ios": ("macos-15-intel", "signed-input"),
}
LINUX_PACKAGES = (
    "build-essential", "cmake", "ninja-build", "pkg-config", "nasm", "unzip", "patchelf",
    "autoconf", "autoconf-archive", "automake", "libtool-bin",
    "libasound2-dev", "libglib2.0-dev", "libxkbcommon-dev", "libwayland-dev",
    "libgstreamer1.0-dev", "libgstreamer-plugins-base1.0-dev", "gstreamer1.0-tools",
    "gstreamer1.0-plugins-base", "gstreamer1.0-plugins-good",
    "gstreamer1.0-plugins-bad", "gstreamer1.0-libav",
)


def append(name, line):
    with Path(os.environ[name]).open("a", encoding="utf-8") as stream:
        stream.write(line + "\n")


def plan(target, attribution):
    if attribution:
        relative = Path(attribution)
        source = ROOT / relative
        if (relative.is_absolute() or relative.as_posix() != attribution
                or not source.resolve().is_relative_to(ROOT) or source.is_symlink()):
            raise SystemExit("attribution must be a tracked path inside the RFVP checkout")
        subprocess.run(["git", "--literal-pathspecs", "ls-files", "--error-unmatch", "--", attribution],
                       cwd=ROOT, stdout=subprocess.DEVNULL, check=True)
        identity = json.loads(source.read_text(encoding="utf-8"))
        upstream = json.loads((ROOT / ".shinki/source.json").read_text(encoding="utf-8"))["upstream_identity"]
        ref_name = os.environ.get("GITHUB_REF_NAME", "")
        if (set(identity) != {"adapter_branch", "upstream_identity", "release_sequence"}
                or identity["upstream_identity"] != upstream
                or os.environ.get("GITHUB_REF_TYPE") != "branch"
                or not (ref_name == "shinki" or ref_name.startswith("candidate/"))
                or type(identity["release_sequence"]) is not int
                or not 1 <= identity["release_sequence"] <= 9_007_199_254_740_991):
            raise SystemExit("dispatch staging on shinki or a candidate branch with the pinned RFVP attribution")
    matrix = {"include": [{"target": triple, "runner": runner, "mode": mode}
                          for triple, (runner, mode) in ROWS.items() if target in (None, triple)]}
    append("GITHUB_OUTPUT", f"matrix={json.dumps(matrix, separators=(',', ':'))}")


def run(*args, env=None, stdout=None):
    subprocess.run(args, cwd=ROOT, env=env, stdout=stdout, check=True)


def linux_dependencies(env):
    if os.environ.get("GITHUB_ACTIONS") == "true":
        run("sudo", "apt-get", "update")
        run("sudo", "apt-get", "install", "-y", "--no-install-recommends", *LINUX_PACKAGES)
    run("pkg-config", "--exists", "alsa", "gstreamer-1.0", "gstreamer-app-1.0", "gstreamer-video-1.0", env=env)
    for element in ("appsrc", "h264parse", "decodebin", "videoconvert", "appsink", "avdec_h264"):
        run("gst-inspect-1.0", element, env=env, stdout=subprocess.DEVNULL)


def msvc_environment(env):
    redist = "VCTOOLSREDISTDIR"
    if env.get("VSCMD_ARG_TGT_ARCH") == "x64" and env.get(redist) and Path(env[redist], "x64").is_dir():
        return
    vswhere = Path(env["PROGRAMFILES(X86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    path = subprocess.check_output([
        vswhere, "-latest", "-version", "[17.0,18.0)", "-products", "*", "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath",
    ], text=True).strip()
    if not path:
        raise SystemExit("Visual Studio 2022 with the x64 C++ toolset is required")
    batch = Path(path) / "Common7/Tools/VsDevCmd.bat"
    output = subprocess.check_output(
        f'cmd.exe /d /u /s /c "call "{batch}" -arch=amd64 -host_arch=amd64 >nul && set"',
        encoding="utf-16-le", env=env,
    )
    # On Windows os.environ and the subprocess environment use case-insensitive keys.
    for line in output.splitlines():
        key, sep, value = line.partition("=")
        if key and sep:
            env[key.upper()] = value
    if not env.get(redist) or not Path(env[redist], "x64").is_dir():
        raise SystemExit("the x64 Visual C++ redistributables are required")


def android_environment(target, env):
    sdk = Path(env["ANDROID_HOME"]).resolve()
    ndk = sdk / "ndk" / NDK
    if os.environ.get("GITHUB_ACTIONS") == "true" and not ndk.is_dir():
        sdkmanager = sdk / "cmdline-tools/latest/bin/sdkmanager"
        subprocess.run([sdkmanager, f"--sdk_root={sdk}", "--licenses"],
                       cwd=ROOT, env=env, input="y\n" * 100, text=True, check=True)
        run(sdkmanager, f"--sdk_root={sdk}", "--channel=0", f"ndk;{NDK}", env=env)
    props = ndk / "source.properties"
    if not props.is_file() or not any(
        line.partition("=")[0].strip() == "Pkg.Revision" and line.partition("=")[2].strip() == NDK
        for line in props.read_text(encoding="utf-8").splitlines()
    ):
        raise SystemExit(f"install the Android NDK {NDK} under ANDROID_HOME/ndk")
    tools = ndk / "toolchains/llvm/prebuilt/linux-x86_64/bin"
    clang = tools / f"{target}{ANDROID_API}-clang"
    clangxx = tools / f"{target}{ANDROID_API}-clang++"
    ar = tools / "llvm-ar"
    for tool in (clang, clangxx, ar):
        if not os.access(tool, os.X_OK):
            raise SystemExit(f"missing NDK compiler or archiver: {tool}")
    key = target.replace("-", "_")
    env.update({
        "ANDROID_NDK_HOME": str(ndk),
        f"CARGO_TARGET_{key.upper()}_LINKER": str(clang),
        f"CC_{key}": str(clang),
        f"CXX_{key}": str(clangxx),
        f"AR_{key}": str(ar),
    })


def apple_environment(target, env):
    if target.endswith("-darwin"):
        sdk = "macosx"
        env.pop("IPHONEOS_DEPLOYMENT_TARGET", None)
        env["MACOSX_DEPLOYMENT_TARGET"] = "13.0"
    else:
        sdk = "iphoneos" if target == "aarch64-apple-ios" else "iphonesimulator"
        env.pop("MACOSX_DEPLOYMENT_TARGET", None)
        env["IPHONEOS_DEPLOYMENT_TARGET"] = "16.0"
    run("xcrun", "--sdk", sdk, "--show-sdk-path", env=env)
    if os.environ.get("GITHUB_ACTIONS") == "true":
        missing = [name for tool, name in (("pkg-config", "pkgconf"), ("cmake", "cmake"), ("ninja", "ninja"), ("nasm", "nasm"))
                   if not shutil.which(tool)]
        if missing:
            run("brew", "install", *missing, env=env)


def subtitle_runtime_dir(messages):
    # Windows resolves FriBidi when the test executable is loaded.
    directories = set()
    with messages.open(encoding="utf-8") as stream:
        for line in stream:
            item = json.loads(line)
            if item.get("reason") != "build-script-executed":
                continue
            report = Path(item["out_dir"]) / "native-inputs.json"
            if report.is_file():
                for name in json.loads(report.read_text(encoding="utf-8"))["runtime"]:
                    dll = Path(name)
                    if dll.name.lower() == "fribidi-0.dll" and dll.is_file():
                        directories.add(dll.parent)
    if len(directories) != 1:
        raise RuntimeError(f"Expected a single FriBidi runtime directory, got {directories}")
    return directories.pop()


def build(target, out):
    env = dict(os.environ)
    host = "win32" if target.endswith("-msvc") else "darwin" if "-apple-" in target else "linux"
    if sys.platform != host:
        raise SystemExit(f"{target} requires a {host} build host")
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    messages = out / "cargo.jsonl"
    pending = out / "cargo.jsonl.pending"
    messages.unlink(missing_ok=True)
    env.update({"RUSTUP_TOOLCHAIN": RUST, "CARGO_NET_GIT_FETCH_WITH_CLI": "true"})
    env.setdefault("CARGO_TARGET_DIR", str(out / "target"))
    env.setdefault("SHINKI_EMU_WORK_ROOT", str(out / "native-work"))
    run("rustup", "toolchain", "install", RUST, "--profile", "minimal", env=env)
    run("rustup", "target", "add", "--toolchain", RUST, target, env=env)
    if host == "win32":
        msvc_environment(env)
    elif host == "linux":
        linux_dependencies(env)
        if target.endswith("-android"):
            android_environment(target, env)
    else:
        # Tests run on the macOS host; do not apply iOS deployment settings to them.
        apple_environment(target if target.endswith("-darwin") else "aarch64-apple-darwin", env)
    if "GITHUB_ENV" in os.environ:
        for key in ("RUSTUP_TOOLCHAIN", "ANDROID_NDK_HOME", "VCToolsRedistDir"):
            value = env.get(key.upper() if host == "win32" else key)
            if value is not None:
                append("GITHUB_ENV", f"{key}={value}")

    options = ("--locked", "--release", "--lib", "-p", PACKAGE, "--no-default-features", "--features", FEATURE)
    if host != "win32":
        run("cargo", "test", "--target", "host-tuple", *options, env=env)
    if target == "x86_64-unknown-linux-gnu":
        run("cargo", "test", "--target", "host-tuple", "--locked", "--release", "--lib",
            "-p", PACKAGE, "-p", "rfvp", "--no-default-features", "--features", f"{PACKAGE}/{FEATURE}",
            "native_acceptance::", env=env)
    if "-ios" in target:
        apple_environment(target, env)
    if target.endswith("-android"):
        # Compile the Android-only JavaVM/Application negotiation regression.
        run("cargo", "test", "--target", target, "--no-run", *options, env=env)
    try:
        with pending.open("wb") as output:
            run("cargo", "build", "--target", target, "--message-format=json", *options, env=env, stdout=output)
        if host == "win32":
            env["PATH"] = str(subtitle_runtime_dir(pending)) + os.pathsep + env["PATH"]
            run("cargo", "test", "--target", target, *options, env=env)
        pending.replace(messages)
    finally:
        pending.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", choices=ROWS)
    parser.add_argument("--mode", choices=("standalone", "signed-input"))
    parser.add_argument("--out", type=Path)
    parser.add_argument("--plan", action="store_true")
    parser.add_argument("--attribution", default="")
    args = parser.parse_args()
    if args.plan and args.mode is None and args.out is None:
        plan(args.target, args.attribution)
    elif not args.plan and not args.attribution and args.target and args.mode == ROWS[args.target][1] and args.out:
        build(args.target, args.out)
    else:
        parser.error("use --plan, or pass --target with its matching --mode and --out")


if __name__ == "__main__":
    main()
