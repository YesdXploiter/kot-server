"""Puts a new version from the `next` folder in place and restarts the server. A player in the middle of a raid is waited for up to a minute.

    cargo build --release -p server --target-dir target/next    build without disturbing the live server
    cp target/next/release/kot.exe next/                        a new page (the panel folder) and tables from content go there too
    python tools/install.py [options of the server]             --lan if there are none

What is not in `next` stays as it was. Before that the data is copied to `backup`, over the previous copy.
"""
import json, os, shutil, subprocess, sys, time, urllib.request
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
NAME = "kot.exe" if os.name == "nt" else "kot"
NEXT, EXE, PANEL = HOME / "next", HOME / "target/release" / NAME, "http://127.0.0.1:8379/"


def ask(name, body=None):
    data = None if body is None else json.dumps(body).encode()
    return json.load(urllib.request.urlopen(urllib.request.Request(PANEL + name, data, {"X-Control": "1"}), timeout=10))


def raiding():
    """Players in the middle of a raid: a restart would take their loot away."""
    ask("save", {})
    people = [one["id"] for one in ask("state")["accounts"] if not one["bot"]]
    raids = {id: json.loads((HOME / f"data/accounts/{id}.json").read_text("utf8")).get("raid") for id in people}
    return [id for id, raid in raids.items() if raid and raid.get("loot") is None and time.time() - raid["opened"] < 900]


def stop():
    try:
        for _ in range(12):
            if not raiding():
                break
            time.sleep(5)
        else:
            sys.exit("a raid is on, try later")
        ask("console", {"line": "quit"})
    except OSError:
        print("the server was off")
    for _ in range(100):  # the old server is still writing its data and only then lets the file go
        try:
            return EXE.open("r+b").close()
        except FileNotFoundError:
            return
        except OSError:
            time.sleep(0.2)
    sys.exit("the old server did not stop")


def put():
    if (HOME / "data").exists():
        shutil.rmtree(HOME / "backup", ignore_errors=True)
        shutil.copytree(HOME / "data", HOME / "backup")
    for new in NEXT.iterdir() if NEXT.exists() else []:
        place = {NAME: EXE, "panel": HOME / "panel"}.get(new.name, HOME / "content" / new.name)
        if place.is_dir():
            shutil.rmtree(place)
        os.replace(new, place)
        print("installed", place.relative_to(HOME))
    if NEXT.exists():
        NEXT.rmdir()


def start(options):
    (HOME / "data").mkdir(exist_ok=True)
    if os.name == "nt":  # its own console window, minimized
        window = subprocess.STARTUPINFO(dwFlags=subprocess.STARTF_USESHOWWINDOW, wShowWindow=7)
        line = f'title King of Thieves & "{EXE.relative_to(HOME)}" {subprocess.list2cmdline(options)} 2>>data\\errors.log'
        subprocess.Popen(f'cmd /c "{line}"', cwd=HOME, creationflags=subprocess.CREATE_NEW_CONSOLE, startupinfo=window)
    else:
        errors = open(HOME / "data/errors.log", "ab")
        subprocess.Popen([EXE, *options], cwd=HOME, stdin=subprocess.DEVNULL, stdout=errors, stderr=errors, start_new_session=True)
    for _ in range(100):
        time.sleep(0.2)
        try:
            return print("running, accounts:", len(ask("state")["accounts"]))
        except OSError:
            pass
    print("DID NOT START:", (HOME / "data/errors.log").read_text("utf8", "replace")[-500:])


if any(word in ("-h", "--help") for word in sys.argv[1:]):
    sys.exit(__doc__)
stop()
put()
start(sys.argv[1:] or ["--lan"])
