#!/usr/bin/env python3
"""
Project Re:Code — Fast, Zero-Bloat Android ARM64 APK Builder (4 GB RAM Friendly).

Steps:
  1. Stages 3DS Agumon app icon (`mipmap-xxxhdpi/ic_launcher.png`) and HUD PNG assets.
  2. Cross-compiles `zakuro-android` Rust crate -> `libproject_recode.so` (aarch64-linux-android).
  3. Verifies/includes ARM64 AOT `lib00040000000afc00.so` inside `jniLibs/arm64-v8a/`.
  4. Compiles resources (`aapt2`), Java 17 (`javac`), DEX (`d8`), packs aligned `.so` libs,
     runs `zipalign -p 4`, and signs `dist/ProjectReCode-Android-arm64.apk` with `apksigner`.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path


def find_project_root() -> Path:
    return Path(__file__).resolve().parents[2]


def find_android_sdk() -> Path:
    for var in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        v = os.environ.get(var)
        if v and Path(v).is_dir():
            return Path(v)
    cand = Path(os.environ.get("LOCALAPPDATA", "")) / "Android" / "Sdk"
    if cand.is_dir():
        return cand
    raise FileNotFoundError("Android SDK not found.")


def find_ndk(sdk: Path) -> Path:
    ndk_root = sdk / "ndk"
    versions = sorted([d for d in ndk_root.iterdir() if d.is_dir()], reverse=True)
    if not versions:
        raise FileNotFoundError("Android NDK not found under Sdk/ndk")
    return versions[0]


def find_jdk17() -> Path:
    for cand in (
        Path(r"C:\Program Files\Eclipse Adoptium\jdk-17.0.19.10-hotspot"),
        Path(os.environ.get("JAVA_HOME", "")),
    ):
        if (cand / "bin" / "javac.exe").is_file():
            return cand
    for root in (Path(r"C:\Program Files\Eclipse Adoptium"), Path(r"C:\Program Files\Java")):
        if root.is_dir():
            for d in sorted(root.glob("jdk-17*"), reverse=True):
                if (d / "bin" / "javac.exe").is_file():
                    return d
    raise FileNotFoundError("JDK 17 (javac.exe) not found.")


def stage_assets_and_icons(root: Path) -> None:
    app_main = root / "android" / "app" / "src" / "main"
    # App launcher icon (original 3DS pixel-art Agumon!)
    src_ico = root / "assets" / "icons" / "agumon-icon.png"
    src_ico48 = root / "assets" / "icons" / "agumon-icon-48.png"
    for density, src in (
        ("mipmap-mdpi", src_ico48),
        ("mipmap-hdpi", src_ico),
        ("mipmap-xhdpi", src_ico),
        ("mipmap-xxhdpi", src_ico),
        ("mipmap-xxxhdpi", src_ico),
    ):
        if src.is_file():
            dst = app_main / "res" / density / "ic_launcher.png"
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

    # Copy HUD icons + Agumon icon into APK assets/
    assets_hud = app_main / "assets" / "hud"
    assets_icons = app_main / "assets" / "icons"
    assets_hud.mkdir(parents=True, exist_ok=True)
    assets_icons.mkdir(parents=True, exist_ok=True)
    for p in (root / "assets" / "hud").glob("*.png"):
        shutil.copy2(p, assets_hud / p.name)
    if src_ico.is_file():
        shutil.copy2(src_ico, assets_icons / "agumon-icon.png")


def build_rust_runtime(root: Path, ndk: Path, api: int) -> Path:
    host_tag = "windows-x86_64" if os.name == "nt" else "linux-x86_64"
    bin_dir = ndk / "toolchains" / "llvm" / "prebuilt" / host_tag / "bin"
    clang = bin_dir / ("clang.exe" if os.name == "nt" else "clang")
    ar = bin_dir / ("llvm-ar.exe" if os.name == "nt" else "llvm-ar")
    strip = bin_dir / ("llvm-strip.exe" if os.name == "nt" else "llvm-strip")

    zakuro_src = root / "extern" / "runtime-engine" / "zakuro-src"
    env = os.environ.copy()
    cargo_bin = Path.home() / ".cargo" / "bin"
    env["PATH"] = f"{cargo_bin};{bin_dir};{env.get('PATH', '')}"
    # Use clang.exe directly (not .cmd wrapper) so spaces in workspace paths never break cmd.exe!
    env["CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"] = str(clang)
    env["CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS"] = f"-C link-arg=--target=aarch64-linux-android{api}"
    env["CARGO_TARGET_AARCH64_LINUX_ANDROID_AR"] = str(ar)
    env["CC_aarch64_linux_android"] = str(clang)
    env["CFLAGS_aarch64_linux_android"] = f"--target=aarch64-linux-android{api}"
    # 4 GB RAM-safe Cargo build limits
    env["CARGO_BUILD_JOBS"] = "2"
    env["CARGO_PROFILE_RELEASE_LTO"] = "false"
    env["CARGO_PROFILE_RELEASE_DEBUG"] = "0"
    env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"] = "4"

    print("[1/4] Cross-compiling zakuro-android (Rust -> arm64-v8a libproject_recode.so)...")
    res = subprocess.run(
        ["cargo", "build", "--release", "--target", "aarch64-linux-android", "-p", "zakuro-android"],
        cwd=zakuro_src,
        env=env,
    )
    if res.returncode != 0:
        raise RuntimeError(f"cargo build zakuro-android failed (exit {res.returncode})")

    built_so = zakuro_src / "target" / "aarch64-linux-android" / "release" / "libproject_recode.so"
    jni_dir = root / "android" / "app" / "src" / "main" / "jniLibs" / "arm64-v8a"
    jni_dir.mkdir(parents=True, exist_ok=True)
    dst_so = jni_dir / "libproject_recode.so"
    shutil.copy2(built_so, dst_so)
    if strip.is_file():
        subprocess.run([str(strip), "--strip-unneeded", str(dst_so)], check=False)
    print(f"  [OK] Staged {dst_so.name} ({dst_so.stat().st_size / (1024 * 1024):.1f} MB)")
    return dst_so


def build_apk(root: Path, sdk: Path, jdk: Path) -> Path:
    bt_dir = sorted((sdk / "build-tools").iterdir(), reverse=True)[0]
    plat_jar = sorted((sdk / "platforms").glob("android-*"), reverse=True)[0] / "android.jar"

    aapt2 = bt_dir / "aapt2.exe"
    d8 = bt_dir / "d8.bat"
    zipalign = bt_dir / "zipalign.exe"
    apksigner = bt_dir / "apksigner.bat"
    javac = jdk / "bin" / "javac.exe"
    keytool = jdk / "bin" / "keytool.exe"

    app_main = root / "android" / "app" / "src" / "main"
    work = root / "build" / "android"
    res_flat = work / "res_flat"
    gen_java = work / "gen_java"
    classes_dir = work / "classes"
    dex_dir = work / "dex"
    for d in (res_flat, gen_java, classes_dir, dex_dir):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)

    env = os.environ.copy()
    env["JAVA_HOME"] = str(jdk)
    env["PATH"] = f"{jdk / 'bin'};{env.get('PATH', '')}"

    print("[2/4] Compiling Android resources & manifest (aapt2)...")
    res_zip = work / "compiled_res.zip"
    subprocess.run(
        [str(aapt2), "compile", "--dir", str(app_main / "res"), "-o", str(res_zip)],
        check=True,
        env=env,
    )

    base_apk = work / "base_unaligned.apk"
    subprocess.run(
        [
            str(aapt2),
            "link",
            "-o",
            str(base_apk),
            "-I",
            str(plat_jar),
            "--manifest",
            str(app_main / "AndroidManifest.xml"),
            "--java",
            str(gen_java),
            "-A",
            str(app_main / "assets"),
            str(res_zip),
        ],
        check=True,
        env=env,
    )

    print("[3/4] Compiling Java 17 sources -> classes.dex (javac + d8)...")
    java_files = [str(p) for p in (app_main / "java").rglob("*.java")] + [str(p) for p in gen_java.rglob("*.java")]
    subprocess.run(
        [
            str(javac),
            "-source",
            "11",
            "-target",
            "11",
            "-encoding",
            "UTF-8",
            "-classpath",
            str(plat_jar),
            "-d",
            str(classes_dir),
            *java_files,
        ],
        check=True,
        env=env,
    )
    class_files = [str(p) for p in classes_dir.rglob("*.class")]
    subprocess.run(
        [str(d8), "--release", "--min-api", "26", "--lib", str(plat_jar), "--output", str(dex_dir), *class_files],
        check=True,
        env=env,
    )

    print("[4/4] Packing ARM64 native libraries, zipaligning & signing APK...")
    packed_apk = work / "packed_unaligned.apk"
    with zipfile.ZipFile(base_apk, "r") as zin, zipfile.ZipFile(packed_apk, "w", compression=zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            # Keep resources.arsc uncompressed for Android 11+ (R+ requirement!)
            ctype = zipfile.ZIP_STORED if item.filename == "resources.arsc" else zipfile.ZIP_DEFLATED
            zout.writestr(item.filename, data, compress_type=ctype)
        zout.write(dex_dir / "classes.dex", "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
        jni_arm64 = app_main / "jniLibs" / "arm64-v8a"
        if jni_arm64.is_dir():
            for so in sorted(jni_arm64.glob("*.so")):
                # With extractNativeLibs=true, compressed .so cuts APK size ~65% and extracts to nativeLibraryDir!
                zout.write(so, f"lib/arm64-v8a/{so.name}", compress_type=zipfile.ZIP_DEFLATED)
                print(f"  [APK] + lib/arm64-v8a/{so.name} ({so.stat().st_size / (1024 * 1024):.1f} MB)")

    aligned_apk = work / "aligned.apk"
    if aligned_apk.exists():
        aligned_apk.unlink()
    subprocess.run([str(zipalign), "-f", "4", str(packed_apk), str(aligned_apk)], check=True, env=env)

    keystore = work / "project-recode-debug.keystore"
    if not keystore.is_file():
        subprocess.run(
            [
                str(keytool),
                "-genkeypair",
                "-v",
                "-keystore",
                str(keystore),
                "-storepass",
                "projectrecode",
                "-alias",
                "projectrecode",
                "-keypass",
                "projectrecode",
                "-keyalg",
                "RSA",
                "-keysize",
                "2048",
                "-validity",
                "10000",
                "-dname",
                "CN=Project Re:Code, O=Project Re:Code, C=ES",
            ],
            check=True,
            env=env,
        )

    out_dir = root / "dist"
    out_dir.mkdir(parents=True, exist_ok=True)
    final_apk = out_dir / "ProjectReCode-Android-arm64.apk"
    subprocess.run(
        [
            str(apksigner),
            "sign",
            "--ks",
            str(keystore),
            "--ks-pass",
            "pass:projectrecode",
            "--ks-key-alias",
            "projectrecode",
            "--key-pass",
            "pass:projectrecode",
            "--out",
            str(final_apk),
            str(aligned_apk),
        ],
        check=True,
        env=env,
    )
    subprocess.run([str(apksigner), "verify", "--verbose", str(final_apk)], check=True, env=env)
    print(f"\n[OK] Signed Android ARM64 APK ready: {final_apk} ({final_apk.stat().st_size / (1024 * 1024):.1f} MB)")
    return final_apk


def main() -> int:
    parser = argparse.ArgumentParser(description="Build Project Re:Code Android ARM64 APK")
    parser.add_argument("--skip-rust", action="store_true", help="Skip Rust cross-compile (repack APK only)")
    parser.add_argument("--api", type=int, default=26)
    args = parser.parse_args()

    root = find_project_root()
    sdk = find_android_sdk()
    ndk = find_ndk(sdk)
    jdk = find_jdk17()

    stage_assets_and_icons(root)
    if not args.skip_rust:
        build_rust_runtime(root, ndk, args.api)
    build_apk(root, sdk, jdk)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
