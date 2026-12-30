"""Build a local portable ZIP from locked dependencies. No install or upload."""
import argparse
import hashlib
import json
import os
import plistlib
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

sys.dont_write_bytecode = True
from notices import ROOT, notices, output


def run(*args, work=ROOT, env=None):
    subprocess.run(args, cwd=work, env=env, check=True)


def release_env(build):
    # Stripping symbols does not remove file!() or panic locations. Remap
    # paths at compile time, including generated bindings in OUT_DIR.
    env = os.environ.copy()
    flags = env.get("CARGO_ENCODED_RUSTFLAGS")
    args = flags.split("\x1f") if flags else env.get("RUSTFLAGS", "").split()
    cargo = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    paths = [(Path.home(), "home"), (ROOT, "netcad"), (cargo, "cargo"), (build, "build")]
    for path, alias in paths:
        args.append(f"--remap-path-prefix={path}={alias}")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(args)
    return env


def icon(icons, mac):
    def png(n):
        return (icons / f"{n}.png").read_bytes()

    if mac:
        entries = []
        for n, tag in [(16, b"icp4"), (32, b"icp5"), (64, b"icp6"), (128, b"ic07"),
                       (256, b"ic08"), (512, b"ic09"), (1024, b"ic10")]:
            data = png(n)
            entries.append(struct.pack(">4sI", tag, len(data)+8) + data)
        blob = b"".join(entries)
        return struct.pack(">4sI", b"icns", len(blob)+8) + blob
    sizes = [16, 24, 32, 48, 64, 128, 256]
    entries = [struct.pack("<3H", 0, 1, len(sizes))]
    blob = bytearray()
    for n in sizes:
        data = png(n)
        offset = 6 + 16 * len(sizes) + len(blob)
        entries.append(struct.pack("<4B2H2I", n % 256, n % 256, 0, 0, 1, 32, len(data), offset))
        blob.extend(data)
    return b"".join(entries) + bytes(blob)


def resource(tmp, version, target):
    (tmp / "NetCAD.ico").write_bytes(icon(tmp / "icons", False))
    script = (ROOT / "resources/netcad.rc").read_text(encoding="utf-8")
    rc = tmp / "netcad.rc"
    rc.write_text(f'#define NETCAD_NUM_VERSION {version.replace(".", ",")},0\n'
                  f'#define NETCAD_VERSION "{version}"\n' + script, encoding="ascii")
    if target.endswith("msvc"):
        result = tmp / "netcad.res"
        run("rc.exe", "/nologo", "/fo", result.name, rc.name, work=tmp)
    else:
        result = tmp / "netcad.o"
        run("x86_64-w64-mingw32-windres", "-i", rc.name, "-O", "coff", "-o", result.name, work=tmp)
    return result


def macos(build, tmp, folder, version):
    app = folder / "NetCAD.app"
    contents = app / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    info = plistlib.loads((ROOT / "resources/Info.plist").read_bytes())
    info["CFBundleShortVersionString"] = version
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    (contents / "Resources/NetCAD.icns").write_bytes(icon(tmp / "icons", True))
    shutil.copy(build / "netcad", contents / "MacOS/netcad")
    shutil.copy(build / "netcad-cli", folder)
    for binary in (app, folder / "netcad-cli"):
        run("codesign", "--force", "--sign", "-", binary)
        run("codesign", "--verify", "--strict", binary)


def build_package(target, dest, mingw):
    metadata = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "netcad")
    host = next(l.split()[1] for l in output("rustc", "-vV").splitlines() if l.startswith("host:"))
    target = target or host
    mac = target in ("aarch64-apple-darwin", "x86_64-apple-darwin")
    if mac and sys.platform != "darwin":
        sys.exit("A Mac is required to sign the app bundle.")
    if not mac and target not in ("x86_64-pc-windows-gnullvm", "x86_64-pc-windows-msvc"):
        sys.exit(f"Unsupported release target: {target}")
    platform = ("macos-arm64" if target.startswith("aarch64") else "macos-x64") if mac else "windows-x64"
    # A concurrent cargo test --release may also publish a CLI executable in
    # the normal target directory, compiled without the distribution flags.
    build = Path(metadata["target_directory"]) / "portable"
    flags = ["--locked", "--offline", "--release", "--target-dir", str(build)]
    env = release_env(build)
    if host != target:
        flags.extend(["--target", target])
        build /= target
    build /= "release"
    dest.mkdir(exist_ok=True, parents=True)
    archive = dest / f"NetCAD-{version}-{platform}.zip"
    with TemporaryDirectory(prefix="netcad-build-") as tempdir:
        tmp = Path(tempdir).resolve()
        folder = tmp / "NetCAD"
        folder.mkdir()
        for example, subdir in [("icons", "icons"), ("draw", "normal"), ("acceptance", "ports"),
                                ("infrastructure", "infrastructure"), ("rough", "rough")]:
            run("cargo", "run", "--locked", "--offline", "--no-default-features",
                "--example", example, "--", tmp / subdir)
        run("cargo", "build", *flags, "--bin", "netcad-cli", env=env)
        if mac:
            run("cargo", "build", *flags, "--bin", "netcad", env=env)
            macos(build, tmp, folder, version)
        else:
            res = resource(tmp, version, target)
            run("cargo", "rustc", *flags, "--bin", "netcad", "--", "-C", f"link-arg={res}", env=env)
            for name in ("netcad.exe", "netcad-cli.exe"):
                shutil.copy(build / name, folder)
        notices(target, folder, mingw)
        shutil.copyfile(ROOT / "LICENSE", folder / "LICENSE")
        shutil.copyfile(ROOT / "Docs/portable.txt", folder / "README.txt")
        samples = folder / "samples"
        samples.mkdir()
        for name in ("commands.json", "edge-device.ncadlib"):
            shutil.copyfile(ROOT / "examples" / name, samples / name)
        shutil.copyfile(ROOT / "resources/standard.ncadlib", samples / "Standard.ncadlib")
        for category in ("libraries", "icons"):
            packs = samples / category
            packs.mkdir()
            for library in sorted((ROOT / "resources" / category).glob("*.ncadlib")):
                shutil.copyfile(library, packs / library.name)
        for subdir in ("normal", "ports", "infrastructure", "rough"):
            for f in sorted((tmp / subdir).iterdir()):
                if f.suffix in (".ncad", ".xlsx", ".ncadlib"):
                    shutil.copyfile(f, samples / f.name)
        # Build and test in isolation so a failure cannot replace a good archive.
        part = tmp / archive.name
        with ZipFile(part, "w", ZIP_DEFLATED, compresslevel=9) as z:
            for file in sorted(folder.rglob("*")):
                if file.is_file():
                    z.write(file, file.relative_to(tmp).as_posix())
        digest = hashlib.sha256(part.read_bytes()).hexdigest()
        checksum = part.with_suffix(".zip.sha256")
        checksum.write_text(digest + "  " + part.name + "\n", encoding="ascii")
        run(sys.executable, ROOT / "tests/verify_package.py", part)
        for f in (part, checksum):
            stage = dest / (f.name + ".part")
            with stage.open("xb") as staged, f.open("rb") as source:
                shutil.copyfileobj(source, staged)
            os.replace(stage, dest / f.name)
    print(archive)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", help="Rust target triple. Defaults to the host.")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    parser.add_argument("--mingw", type=Path, help="LLVM-MinGW root, if not on PATH")
    args = parser.parse_args()
    build_package(args.target, args.out.resolve(), args.mingw)
