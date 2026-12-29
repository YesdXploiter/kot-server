"""Packs the built programs with everything they need into an archive for a release.

    cargo build --release
    python tools/pack.py v0.1.0        makes target/kot-server-v0.1.0-windows-x64.zip

Only files known to git get in, so keys, accounts and copies of the game can't.
"""
import json, os, platform, subprocess, sys, zipfile
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", HOME / "target"))
PROGRAMS = ["kot.exe", "patcher.exe"] if os.name == "nt" else ["kot", "patcher"]
SYSTEM = f"{platform.system().lower()}-{'x64' if platform.machine().lower() in ('amd64', 'x86_64') else platform.machine().lower()}"


def output(*words):
    return subprocess.run(words, cwd=HOME, check=True, capture_output=True, encoding="utf8").stdout


def linked():
    """Other people's libraries inside the programs."""
    names = output("cargo", "tree", "--locked", "-e", "normal", "--prefix", "none", "-f", "{p}", "-p", "server", "-p", "patcher")
    names = {tuple(line.split()[:2]) for line in names.splitlines() if line}
    every = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    return [one for one in every if one["source"] and (one["name"], "v" + one["version"]) in names]


def notices():
    """Their licenses ask to be passed on with the programs."""
    parts = ["The programs contain these libraries. Each is under its own license."]
    for one in linked():
        folder = Path(one["manifest_path"]).parent
        texts = [file for file in sorted(folder.iterdir()) if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE"))]
        if not texts:
            print("no license text in", one["name"], one["version"])
        parts.append("\n".join(["=" * 80, f"{one['name']} {one['version']}: {one['license']}", one["repository"] or "", ""] + [text.read_text("utf8") for text in texts]))
    return "\n\n".join(parts)


def pack(version):
    name = f"kot-server-{version}-{SYSTEM}"
    archive = TARGET / f"{name}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as box:
        for program in PROGRAMS:
            box.write(TARGET / "release" / program, f"{name}/{program}")
        for file in output("git", "ls-files", "content", "panel", "docs", "README.md", "LICENSE").splitlines():
            box.write(HOME / file, f"{name}/{file}")
        box.writestr(f"{name}/THIRD-PARTY.txt", notices())
    print(archive)


pack(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
