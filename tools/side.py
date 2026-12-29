"""A trial copy next to the live server: its own folder, its own ports, a copy of the data. The live server is not touched.

    python tools/side.py start [page folder]    panel of the copy: http://127.0.0.1:8399/
    python tools/side.py stop                   stop and remove

The program is taken from `next`, or, if it is not there, the current one. Page files can be changed on the fly in `side/panel`.
"""
import json, os, shutil, subprocess, sys, time, urllib.request
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
SIDE, PANEL, EXE = HOME / "side", "http://127.0.0.1:8399/", "kot.exe" if os.name == "nt" else "kot"


def start(page):
    if SIDE.exists():
        sys.exit("there is a copy already, stop it first")
    for name in ("content", "data"):
        shutil.copytree(HOME / name, SIDE / name, ignore=shutil.ignore_patterns("logs", "apk"))
    shutil.copytree(page, SIDE / "panel")
    fresh = HOME / "next" / EXE
    shutil.copy(fresh if fresh.exists() else HOME / "target/release" / EXE, SIDE / EXE)
    ports = ["--http-port", "8397", "--game-port", "8398", "--panel-port", "8399", "--stock-port", "8400"]
    subprocess.Popen([SIDE / EXE, "--certs", HOME / "certs", *ports], cwd=SIDE, stdin=subprocess.PIPE, stdout=open(SIDE / "out.txt", "w"),
                     stderr=subprocess.STDOUT, creationflags=getattr(subprocess, "DETACHED_PROCESS", 0))
    for _ in range(100):
        time.sleep(0.2)
        try:
            urllib.request.urlopen(PANEL + "state").read()
            return print("running:", PANEL)
        except OSError:
            pass
    print("did not start:", (SIDE / "out.txt").read_text("utf8", "replace")[-500:])


def stop():
    try:
        ask = urllib.request.Request(PANEL + "console", json.dumps({"line": "quit"}).encode(), {"X-Control": "1"})
        urllib.request.urlopen(ask, timeout=10).read()
        time.sleep(2)
    except OSError:
        print("the copy was not answering any more")
    shutil.rmtree(SIDE)
    print("removed")


match sys.argv[1:]:
    case ["start"]: start(HOME / "panel")
    case ["start", page]: start(Path(page))
    case ["stop"]: stop()
    case _: sys.exit(__doc__)
