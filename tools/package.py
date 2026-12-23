"""Makes the zip testers download, from a commit and nothing else.

    python tools/package.py [commit]        (default: HEAD)

The commit is exported to a folder of its own in target/package, tested and built there, so
nothing uncommitted and nothing from a folder the game is played from can get in. The zip holds
rcl.exe, a README, the licences, the plugins of plugins/, the plugin guide with its samples, and the complete source
(the GPL wants the source with the program). Beside it goes the
.sha256 file the site's publish script checks.
"""
import hashlib, io, os, re, subprocess, sys, tarfile, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "package"
NOT_SOURCE = {"tools/to-play.ps1"}  # copies a build on one PC; not needed to build

README = """RCL client 0.2.9-r for Windows (64-bit), test version
Build {id}

START
Extract the zip into a new folder of its own and run rcl.exe.
The program is not code-signed, so Windows may say it does not recognise it. Compare the zip's
checksum with the one on the download page. If it matches, choose More info, then Run anyway.
Leave your antivirus and SmartScreen on. If a virus scanner reports the file, do not run it;
tell us.

SETTINGS
The first start copies your keys, camera and other settings from Armagetron Experimental if you
have it, and changes nothing there. Saved passwords are not copied. Without it you start with
the original's keys: Left and Right turn, Down brakes, V switches the view, Enter chats, Tab
shows the scores, Esc opens the menu. Change keys and camera under Player Setup.
An AI agent can set up keys and camera for you: give it AGENT-SETUP.md from this folder.
Settings are kept in user.cfg next to rcl.exe. Delete that file to start over.

PLUGINS
Two come with it, both off: the game is the original until you switch one on, under Plugins in
the main menu. Modern UI has shorter menus with the mouse, its own font, sounds and in-game
display. RCLVA is a preview; it is not connected to anything yet and does not verify you.

UPDATE
Close the game and extract the new version over the old one. user.cfg stays.

NOT IN IT
Left out: split screen, and hosting a game for others. Playing alone against computer players works.
Not there yet: looking around with the mouse, moviepack, other languages, controllers, first
setup, tooltips, recordings, and Mac and Linux versions. The computer players are simpler than the original's.

REPORT A PROBLEM
In #rcl-beta on the RCL Discord. Give the build above, your Windows version and graphics card,
the server you were on, what you did just before, and what you expected.
Do not post user.cfg: it can hold a stored login.

LICENCE
A port of Armagetron Advanced 0.2.9-sty+ct+ap, with its pictures, models and sounds. Copyright by
the Armagetron Advanced team and contributors (AUTHORS.txt). GPL-2.0-or-later, see COPYING.txt.
No warranty. The complete source of this build is in the source folder; source/README.md says how
to build it. Plugins use Lua 5.4, under the MIT licence at the end of source/src/lua/lua.h.
"""


def run(*a, **k):
    return subprocess.run(a, check=True, **k)


def main():
    commit = subprocess.check_output(["git", "rev-parse", (sys.argv[1:] or ["HEAD"])[0] + "^{commit}"], cwd=ROOT, text=True).strip()
    day = subprocess.check_output(["git", "log", "-1", "--format=%cd", "--date=format:%Y%m%d", commit], cwd=ROOT, text=True).strip()
    name = f"0.2.9-r_{day}_{commit[:8]}"
    src = OUT / name / "source"
    if src.parent.exists():
        sys.exit(f"{src.parent} is already there; look at it, then remove it to package this commit again")
    src.mkdir(parents=True)
    tar = subprocess.check_output(["git", "-c", "core.autocrlf=false", "archive", commit], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(tar)) as t:
        t.extractall(src)  # our own archive
    for f in NOT_SOURCE:
        (src / f).unlink(missing_ok=True)
    files = sorted(p for p in src.rglob("*") if p.is_file())

    # its own build folder, and no path of this PC in the program
    home = str(Path.home())
    env = dict(os.environ, CARGO_TARGET_DIR=str(OUT / "build"))
    env["RUSTFLAGS"] = f"-C target-feature=+crt-static --remap-path-prefix={src}=. --remap-path-prefix={home}=~"
    run("cargo", "test", "--release", "--locked", cwd=src, env=env)
    run("cargo", "build", "--release", "--locked", cwd=src, env=env)
    exe = (OUT / "build" / "release" / "rcl.exe").read_bytes()

    put = {
        "rcl.exe": exe,
        "README.txt": README.format(id=name).replace("\n", "\r\n").encode(),
        "COPYING.txt": (src / "COPYING").read_bytes(),
        "AGENT-SETUP.md": (src / "AGENT-SETUP.md").read_bytes(),
        "PLUGINS.md": (src / "PLUGINS.md").read_bytes(),
        "CREDITS.md": (src / "CREDITS.md").read_bytes(),
    }
    a = src / "AUTHORS"
    if not a.exists():
        sys.exit("AUTHORS is missing from the commit")
    put["AUTHORS.txt"] = a.read_bytes()
    for f in files:
        rel = f.relative_to(src).as_posix()
        put["source/" + rel] = f.read_bytes()
        if rel.startswith("samples/"):
            put[rel] = f.read_bytes()

    for d in sorted(p for p in (src / "plugins").iterdir() if p.is_dir()):
        run(sys.executable, "-I", str(src / "tools" / "plugin.py"), "pack", str(d), stdout=subprocess.DEVNULL)
        put[f"plugins/{d.name}.rclp"] = (src / "plugins" / f"{d.name}.rclp").read_bytes()

    # nothing personal: this PC's user name and folders, private files, keys
    user = re.escape(Path.home().name).encode()
    bad = re.compile(rb"(?i)" + user + rb"|[a-z]:[\\/]+users[\\/]|BEGIN [A-Z ]*PRIVATE KEY|PASSWORD 1 \d")
    for n, b in put.items():
        if re.search(r"(^|/)(user|settings)\.cfg$|\.pem$|servers\.txt$", n) and not n.startswith("source/plugins/"):
            sys.exit(f"private file in the package: {n}")
        m = bad.search(b)
        if m and n != "source/src/login.rs" and n != "source/tools/package.py":
            sys.exit(f"personal text in {n}: {m.group(0)!r}")

    top = f"RCL-{name}"
    z = OUT / f"Retrocycles-RCL-{name}-windows-x86_64.zip"
    with zipfile.ZipFile(z, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as o:
        for n in sorted(put):
            i = zipfile.ZipInfo(f"{top}/{n}", (int(day[:4]), int(day[4:6]), int(day[6:]), 0, 0, 0))
            i.compress_type = zipfile.ZIP_DEFLATED
            o.writestr(i, put[n])
    digest = hashlib.sha256(z.read_bytes()).hexdigest()
    Path(str(z) + ".sha256").write_bytes(f"{digest}  {z.name}\n".encode())
    print(f"{z}\n{z.stat().st_size} bytes, rcl.exe {len(exe)} bytes, {len(put)} files\nsha256 {digest}\ncommit {commit}")


if __name__ == "__main__":
    main()
