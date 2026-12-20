"""Generate a dependency inventory from the actual target graph in Cargo.lock."""
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
LICENSES = ROOT / "resources" / "licenses"


def output(*cmd):
    return subprocess.check_output(cmd, text=True, encoding="utf-8", cwd=ROOT).strip()


def dependencies(target):
    # Only regular libraries in the app are distributed. Build scripts, unit
    # tests and proc macros execute on the developer's machine.
    tree = output("cargo", "tree", "--locked", "--offline", "--target", target,
                  "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    keys = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    packages = json.loads(output("cargo", "metadata", "--locked", "--offline",
                                 "--format-version", "1", "--filter-platform", target))["packages"]
    for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
        key = (package["name"], "v" + package["version"])
        if key not in keys:
            continue
        keys.remove(key)
        if key[0] != "netcad":
            yield package
    if keys:
        raise ValueError(f"Missing dependency metadata {keys}")


def source_files(package):
    name = package["name"]
    folder = Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and
             re.match(r"(?i)^(licen[cs]e|unlicen[cs]e|notice|copying|copyright)", f.name)]
    if not files:
        if name.startswith("objc") or name in ("block2", "dispatch2"):
            files = [LICENSES / "objc2-MIT.txt", LICENSES / "objc2.md"]
        elif name == "dispatch":
            # The published crate declares MIT and names Steven Sheldon but
            # does not ship a license text. Reuse the verbatim permission terms.
            files = [LICENSES / "objc2-MIT.txt"]
        elif "github.com/emilk/egui" in (package["repository"] or ""):
            files = [LICENSES / "egui-MIT.txt"]
        elif name == "clipboard-win":
            files = [LICENSES / "clipboard-win.txt"]
        elif "Apache-2.0" in package["license"] and " AND " not in package["license"]:
            files = [ROOT / "LICENSE"]
        else:
            raise ValueError(f"Check notice for {name} {package['version']}")
    if name == "epaint_default_fonts":
        files.extend(sorted((folder / "fonts").glob("*.txt")))
    for f in folder.glob("src/**/LICENSE*"):
        if f.is_file():
            files.append(f)
    if "Apache-2.0" in package["license"] and ROOT / "LICENSE" not in files:
        files.append(ROOT / "LICENSE")
    return files


def notices(target, folder, mingw=None):
    texts = {}
    inventory = []
    for p in dependencies(target):
        used = []
        sources = source_files(p)
        if max(path.stat().st_size for path in sources) < 500:
            raise ValueError(f"Review short license for {p['name']}")
        for path in sources:
            text = path.read_text(encoding="utf-8").strip()
            code = texts.setdefault(text, len(texts) + 1)
            if code not in used:
                used.append(code)
        source = p["repository"] or f"https://crates.io/crates/{p['name']}/{p['version']}"
        refs = ", ".join(f"[{n}]" for n in used)
        entry = f"{p['name']} {p['version']}  |  {p['license']}  |  {refs}\n  {source}"
        if p["name"] == "dispatch":
            entry += "\n  Author in Cargo.toml: " + ", ".join(p["authors"])
        inventory.append(entry)
    dest = folder / "licenses"
    dest.mkdir()
    rust_std = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust/COPYRIGHT-library.html"
    shutil.copyfile(rust_std, dest / "Rust.html")
    for name in ("Apache-2.0", "MIT"):
        shutil.copyfile(rust_std.parent / "licenses" / f"{name}.txt", dest / f"Rust-{name}.txt")
    header = f"""NetCAD — Third-party notices
Target {target}
{output('rustc', '--version')}
For Rust standard library licensing and copyright notices see licenses/Rust.html.
The full license text for NetCAD is included in LICENSE.

The following {len(inventory)} runtime dependencies come from Cargo.lock.
License expressions are from their package manifests. Bracket numbers refer
to notice texts below. Some packages offer more than one license.
The following embedded fonts are provided unmodified by epaint_default_fonts.

Hack-Regular.ttf   Copyright (c) 2018 Source Foundry Authors / Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved.
NotoEmoji-Regular.ttf   Copyright 2013 Google Inc. All Rights Reserved.
Ubuntu-Light.ttf   Copyright 2011 Canonical Ltd.  Licensed under the Ubuntu Font Licence 1.0
emoji-icon-font.ttf   Copyright (c) 2014 John Slegers

"""
    if "gnullvm" in target:
        if mingw is None:
            tool = shutil.which("x86_64-w64-mingw32-clang")
            if tool is None:
                raise ValueError("Specify the LLVM-MinGW distribution used to build this ZIP")
            mingw = Path(tool).parent.parent
        license_dir = Path(mingw) / "x86_64-w64-mingw32/share/mingw32"
        for path in [Path(mingw) / "LICENSE.TXT", license_dir / "COPYING.MinGW-w64-runtime.txt",
                     license_dir / "COPYING.winpthreads.txt", license_dir / "COPYING.winstorecompat.txt"]:
            text = path.read_text(encoding="utf-8").strip()
            code = texts.setdefault(text, len(texts) + 1)
            header += f"LLVM-MinGW {path.name}  [{code}]\n"
    with (folder / "THIRD_PARTY_NOTICES.txt").open("w", encoding="utf-8", newline="\n") as out:
        out.write(header + "\n" + "\n\n".join(inventory))
        for text, n in texts.items():
            out.write(f"\n\n{'-'*68}\n[{n}]\n\n{text}\n")
    print(f"{target}  {len(inventory)} dependencies, {len(texts)} distinct notices")
