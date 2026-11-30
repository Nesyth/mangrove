import datetime
import os
import re
import shutil
import subprocess
import sys
import zipfile

WORKSPACE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIST = os.path.join(WORKSPACE, "assets")
TARGET = os.path.join(WORKSPACE, "target", "package")
OUT_ROOT = os.path.join(WORKSPACE, "release")

BLOCKED = [rb"\\users\\", rb"/users/"]

LOCAL_BLOCKED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "blocked.txt")
if os.path.exists(LOCAL_BLOCKED):
    BLOCKED += [line.strip().lower().encode() for line in open(LOCAL_BLOCKED, encoding="utf-8") if line.strip()]

README = """Mangrove - in-game trainer
===========================

For the game running under a runtime that runs the game's exe as it is.

Install
-------
1. Close the game.
2. Copy winmm.dll and the mangrove folder next to the runtime's exe.
3. Start the game the usual way. In the game press F4 to open the menu.

Nothing is injected: the runtime loads winmm.dll from its own folder, the
file passes every call on to Windows' own winmm.dll and loads Mangrove.

If the menu does not show
-------------------------
- mangrove-loader.txt next to the runtime's exe says what is missing.
- Some runtimes do not load winmm.dll. Delete winmm.dll and copy
  alternative\\xinput1_4.dll next to the runtime's exe instead.
- "THIS GAME VERSION IS NOT SUPPORTED" in the menu: this version of the
  game's exe is not supported yet.

Keys
----
F4            menu
Up / Down     move
Left / Right  previous / next tab; in a list, a page up / down
Enter         pick
Backspace     back
Q / E         previous / next tab
Letters       search in long lists
Noclip        PLAYER > NOCLIP in the menu; while flying W / S and A / D
              move along the camera, Space / Ctrl go up / down, Shift held
              is five times faster (the left stick, R2 / L2 and L3 on a pad)
Pad           home button opens the menu, the d-pad moves, cross picks,
              circle goes back, L1 / R1 change tabs
While the menu is open the game gets no keys, mouse or pad input.

Uninstall
---------
Delete winmm.dll (or xinput1_4.dll) and the mangrove folder.

Mangrove keeps its settings and mangrove.log in the mangrove folder.
Fonts: Barlow and JetBrains Mono, SIL Open Font License 1.1 (mangrove\\fonts\\LICENSE-*.txt).

License
-------
Copyright (C) 2026 Nesyth. Mangrove is free software under the GNU General
Public License, version 3 (LICENSE.txt). It comes with no warranty.
Source code: https://github.com/Nesyth/mangrove
Community:   https://discord.gg/ETTaAG4Bn
"""


def run(cmd, env=None):
    print("+", " ".join(cmd))
    subprocess.run(cmd, cwd=WORKSPACE, env=env, check=True)


def build():
    home = os.path.expanduser("~")
    env = dict(os.environ)
    flags = [
        f"--remap-path-prefix={os.path.join(home, '.cargo')}=cargo",
        f"--remap-path-prefix={os.path.join(home, '.rustup')}=rustup",
        f"--remap-path-prefix={WORKSPACE}=mangrove",
        f"--remap-path-prefix={home}=home",
    ]
    env["RUSTFLAGS"] = " ".join(flags)
    run(["cargo", "build", "--release", "--target-dir", TARGET, "-p", "mangrove-dll", "-p", "mangrove-loader",
         "-p", "mangrove-loader-xinput"], env)
    return os.path.join(TARGET, "release")


def check(path):
    data = open(path, "rb").read().lower()
    hits = sorted({m.group(0).decode(errors="replace") for b in BLOCKED for m in re.finditer(b, data)})
    return hits


def main():
    built = build()
    stamp = datetime.date.today().strftime("%Y%m%d")
    name = f"mangrove-{stamp}"
    out = os.path.join(OUT_ROOT, name)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(os.path.join(out, "mangrove", "fonts"))
    os.makedirs(os.path.join(out, "alternative"))
    shutil.copy(os.path.join(built, "winmm.dll"), out)
    shutil.copy(os.path.join(built, "xinput1_4.dll"), os.path.join(out, "alternative"))
    shutil.copy(os.path.join(built, "mangrove_dll.dll"), os.path.join(out, "mangrove"))
    shutil.copy(os.path.join(DIST, "interiors.txt"), os.path.join(out, "mangrove"))
    for f in os.listdir(os.path.join(DIST, "fonts")):
        if f.lower().endswith((".ttf", ".otf", ".txt")):
            shutil.copy(os.path.join(DIST, "fonts", f), os.path.join(out, "mangrove", "fonts"))
    os.makedirs(os.path.join(out, "mangrove", "art"))
    for art in ("header-sunset-logo@2x.png",):
        if os.path.exists(os.path.join(DIST, "art", art)):
            shutil.copy(os.path.join(DIST, "art", art), os.path.join(out, "mangrove", "art"))
    open(os.path.join(out, "README.txt"), "w", encoding="utf-8", newline="\r\n").write(README)
    license_text = open(os.path.join(WORKSPACE, "LICENSE"), encoding="utf-8").read()
    open(os.path.join(out, "LICENSE.txt"), "w", encoding="utf-8", newline="\r\n").write(license_text)
    bad = {}
    for root, _, files in os.walk(out):
        for f in files:
            p = os.path.join(root, f)
            hits = check(p)
            if hits:
                bad[os.path.relpath(p, out)] = hits
    if bad:
        for f, hits in bad.items():
            print(f"BLOCKED {f}: {hits[:8]}")
        sys.exit(1)
    archive = out + ".zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for root, _, files in os.walk(out):
            for f in files:
                p = os.path.join(root, f)
                z.write(p, os.path.join(name, os.path.relpath(p, out)))
    print("wrote", archive, os.path.getsize(archive), "bytes")


if __name__ == "__main__":
    main()
