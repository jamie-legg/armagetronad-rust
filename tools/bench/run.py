"""Measures this client against the original and writes results.json and the table in the README.

    python tools/bench/run.py [--rcl rcl.exe] [--runs 3] [--only speed,modern,card,list,join,ride,loss] [--no-write]

Everything runs on this PC, in windows nobody sees, against servers on 127.0.0.1. It stops when somebody opens a game.
Without --rcl the committed state is built first. CONDITIONS below say how each number is measured; ORIGINAL.md says what
the original is. Needs Windows, Python 3 and the folder build-original.sh makes (../rcl-bench, or RCL_BENCH).
"""
import argparse, atexit, ctypes, ctypes.wintypes as W, datetime, hashlib, io, json, os, random, re, shutil, subprocess, sys, tarfile, threading, time
from pathlib import Path
import follow

HERE = Path(__file__).resolve().parent; ROOT = HERE.parent.parent
KIT = Path(os.environ.get("RCL_BENCH", ROOT.parent / "rcl-bench")); WORK = ROOT / "target" / "bench"
SOURCE = {"repository": "https://github.com/ArmagetronAd/armagetronad", "branch": "hack-0.2.8-sty+ct+ap",
          "commit": "3a04af0ec8fcb4fd8b82e0177badac2ad6b57816", "changes": "tools/bench/original.patch", "about": "tools/bench/ORIGINAL.md"}
FPS = 240; LINE = 105, 4  # ms there and back, ms of jitter

CONDITIONS = {
    "speed": "Playing alone against computer players in a large arena, 1280x720, no frame limit, no vsync, no sound.",
    "modern": "The same, with the plugin Modern UI switched on in this client. The original has no plugins: its numbers are those above.",
    "card": f"As under Speed with 1 opponent, both held at {FPS} frames a second. The card's own readings, five a second, while riding.",
    "list": "A test master server with 110 servers, each answering after 40 ms; one in eleven never answers. Seconds from the first word to the master.",
    "join": "An empty test server 40 ms away. Seconds from the client's first packet.",
    "ride": f"Both clients at once on one test server with 7 computer players, each over a line of {LINE[0]} ms with {LINE[1]} ms jitter that loses 1% of the packets; {FPS} frames a second. No verdict on where players are drawn: a few centimetres are about 1 ms of riding, and each client notes its places with code of its own.",
    "loss": f"The same line, but the first packet with every third turn is lost on purpose.",
}
TITLES = {"speed": "Speed", "modern": "What the plugin Modern UI costs", "card": "Graphics card", "list": "Server list", "join": "Joining a server", "ride": "Playing online", "loss": "When a turn gets lost"}
# id: group, name, unit, which way is better (None: neither), digits shown
ROWS = {
    "size": ("speed", "Program with its files and plugins; original: the official release", "MB", "lower", 1),
    "start": ("speed", "Start until the first picture", "ms", "lower", 0),
    "load_1": ("speed", "Start a local game, 1 opponent", "ms", "lower", 0),
    "load_15": ("speed", "Start a local game, 15 opponents", "ms", "lower", 0),
    "fps_1": ("speed", "Frames a second, 1 opponent", "", "higher", 0),
    "fps_15": ("speed", "Frames a second, 15 opponents", "", "higher", 0),
    "picture_1": ("speed", "Turn key until the finished picture, 1 opponent", "ms", "lower", 2),
    "picture_15": ("speed", "Turn key until the finished picture, 15 opponents", "ms", "lower", 2),
    "memory": ("speed", "Memory at most", "MB", "lower", 0),
    # "m_" and the name of a row above: measured with Modern UI, the original's number is that of the row above
    "m_start": ("modern", "Start until the first picture", "ms", "lower", 0),
    "m_fps_1": ("modern", "Frames a second, 1 opponent", "", "higher", 0),
    "m_fps_15": ("modern", "Frames a second, 15 opponents", "", "higher", 0),
    "m_picture_1": ("modern", "Turn key until the finished picture, 1 opponent", "ms", "lower", 2),
    "m_memory": ("modern", "Memory at most", "MB", "lower", 0),
    "card_busy": ("card", "Card busy", "%", "lower", 0),
    "card_clock": ("card", "Card's clock", "MHz", None, 0),
    "card_watts": ("card", "Power", "W", "lower", 0),
    "list_first": ("list", "First time: whole list received", "s", "lower", 1),
    "list_answers": ("list", "First time: every living server shown", "s", "lower", 1),
    "list_again": ("list", "Next start: every living server shown", "s", "lower", 1),
    "join_world": ("join", "Until the whole game is received", "s", "lower", 1),
    "join_bike": ("join", "Until the bikes are there (the server decides)", "s", "lower", 1),
    "key_turn": ("ride", "Turn key until the turn leaves the PC", "ms", "lower", 1),
    "key_turn_90": ("ride", "Same, 9 of 10 are faster than", "ms", "lower", 1),
    "diamond": ("ride", "Lag-o-meter (diamond) of the others, in ms of travel", "ms", "lower", 0),
    "others": ("ride", "Others drawn off their place on the server, middle", "m", None, 2),
    "others_90": ("ride", "Same, 9 of 10 are closer than", "m", None, 2),
    "others_99": ("ride", "Same, 99 of 100 are closer than", "m", None, 2),
    "own_90": ("ride", "Own bike drawn off its place, 9 of 10 are closer than", "m", None, 2),
    "walls": ("ride", "Walls behind the others drawn crooked, share of the time", "%", "lower", 1),
    "ping": ("ride", "Ping shown", "ms", None, 0),
    "lost_turn": ("loss", "A lost turn reaches the server after", "ms", "lower", 0),
    "kept_turn": ("loss", "For comparison: a turn that is not lost", "ms", "lower", 0),
}

# ---- starting programs where nobody sees them

u = ctypes.WinDLL("user32", use_last_error=True); k32 = ctypes.WinDLL("kernel32", use_last_error=True); psapi = ctypes.WinDLL("psapi")
u.CreateDesktopW.restype = W.HANDLE; u.CreateDesktopW.argtypes = [W.LPCWSTR, W.LPCWSTR, ctypes.c_void_p, W.DWORD, W.DWORD, ctypes.c_void_p]
class SI(ctypes.Structure): _fields_ = [("cb", W.DWORD), ("r", W.LPWSTR), ("desk", W.LPWSTR), ("title", W.LPWSTR)] + [(n, W.DWORD) for n in "x y xs ys xc yc fa fl".split()] + [("sw", W.WORD), ("r2", W.WORD), ("r3", ctypes.c_void_p), ("i", W.HANDLE), ("o", W.HANDLE), ("e", W.HANDLE)]
class PI(ctypes.Structure): _fields_ = [("p", W.HANDLE), ("t", W.HANDLE), ("pid", W.DWORD), ("tid", W.DWORD)]
class PM(ctypes.Structure): _fields_ = [("cb", W.DWORD), ("pf", W.DWORD)] + [(n, ctypes.c_size_t) for n in "peak ws a b c d page peakpage".split()]
k32.SetErrorMode(0x8003) # a program that cannot start says so to us and not in a box on the screen
FT = ctypes.c_ulonglong()
def now(): k32.GetSystemTimePreciseAsFileTime(ctypes.byref(FT)); return FT.value / 1e7 - 11644473600
DESK = None; MINE = set() # their handles stay open, so no other program gets the same number

class Hidden:
    "a program on a desktop of its own"
    def __init__(self, cmd, cwd, env):
        global DESK
        if not DESK: DESK = u.CreateDesktopW("rclbench", None, None, 0, 0x10000000, None)
        s = SI(); s.cb = ctypes.sizeof(s); s.desk = "rclbench"; self.i = PI()
        full = {**os.environ, **{k: str(v) for k, v in env.items()}}
        block = ctypes.create_unicode_buffer("".join(f"{k}={v}\0" for k, v in sorted(full.items(), key=lambda e: e[0].upper())) + "\0")
        self.t0 = now()
        if not k32.CreateProcessW(None, ctypes.create_unicode_buffer(subprocess.list2cmdline([str(c) for c in cmd])), None, None, False, 0x08000400, block, str(cwd), ctypes.byref(s), ctypes.byref(self.i)):
            raise OSError(ctypes.get_last_error(), cmd[0])
        MINE.add(self.i.pid)
    def over(self): return k32.WaitForSingleObject(self.i.p, 0) == 0
    def memory(self): m = PM(); m.cb = ctypes.sizeof(m); psapi.GetProcessMemoryInfo(self.i.p, ctypes.byref(m), m.cb); return m.peak / 1e6
    def stop(self):
        if not self.over(): k32.TerminateProcess(self.i.p, 0); k32.WaitForSingleObject(self.i.p, 3000)

def press(progs, times, out):
    """Presses the turn keys S and L in every program at the given moments, as Windows would. From outside, so at any
    moment between two pictures. Notes when."""
    u.SetThreadDesktop(DESK); CB = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM); win = {}
    def find(h, _):
        q = W.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(q)); r = W.RECT(); u.GetClientRect(h, ctypes.byref(r))
        if r.right > 600 and u.IsWindowVisible(h): win.setdefault(q.value, h)
        return True
    for n, (at, _) in enumerate(times):
        for p in range(len(progs)):
            t = at + times[n][1][p]
            while now() < t - .002: time.sleep(.001)
            if progs[p].i.pid not in win: u.EnumDesktopWindows(DESK, CB(find), 0)
            h = win.get(progs[p].i.pid)
            if not h: continue
            vk, sc = ((0x4C, 0x26), (0x53, 0x1F), (0x53, 0x1F), (0x4C, 0x26))[n % 4]
            while now() < t: pass
            out[p].append(now()); u.PostMessageW(h, 0x100, vk, 1 | sc << 16)
            time.sleep(.02); u.PostMessageW(h, 0x101, vk, 0xC0000001 - (1 << 32) | sc << 16)

# ---- the two clients

CAMERA = "CAMERA_CUSTOM_BACK 6\nCAMERA_CUSTOM_RISE 4\nCAMERA_CUSTOM_PITCH -.58\nSTART_FOV_1 85\n"
class Client:
    def config(self, d, lines=""):
        d.mkdir(parents=True, exist_ok=True)
        (d / "user.cfg").write_text((HERE / "player.cfg").read_text() + CAMERA + self.own + lines, newline="\n")
    def env(self, d): return {"APPDATA": d / "none", "ProgramFiles(x86)": d / "none"}

def plugins(): d = WORK / "source" / "plugins"; return d if d.is_dir() else ROOT / "plugins"

class Rcl(Client):
    name = "rcl"
    own = "KEYBOARD SCANCODE_S PLAYER_BIND CYCLE_TURN_LEFT 1\nKEYBOARD SCANCODE_L PLAYER_BIND CYCLE_TURN_RIGHT 1\nCAMERA_IMPORTED 1\nKEYS_IMPORTED 1\n"
    def __init__(self, exe): self.exe = exe
    def size(self):
        "with the plugins that come along, packed as they are in the download"
        pack = lambda p: subprocess.run([sys.executable, "-I", str(ROOT / "tools" / "plugin.py"), "pack", str(p)], check=True, stdout=subprocess.DEVNULL)
        d = WORK / "packed"; shutil.rmtree(d, ignore_errors=True); shutil.copytree(plugins(), d)
        for p in [p for p in d.iterdir() if p.is_dir()]: pack(p)
        return (self.exe.stat().st_size + sum(p.stat().st_size for p in d.glob("*.rclp"))) / 1e6
    def speed(self, d, ais, fps=0):
        self.config(d, f"ARMAGETRON_VSYNC 2\nSWAP_MODE 0\nWINDOW_SIZE 1280 x 720\nSP_NUM_AIS {ais}\nMAX_FPS {fps}\n{ALONE}")
        exe = Path(shutil.copy(self.exe, d / "rcl.exe"))
        return Hidden([exe, "--bench", "marks", "--script", "1.5 k13;1.54 n13;2 k13;2.04 n13;2.4 k40;2.44 n40;2.8 k13;2.84 n13"], d, self.env(d))
    def online(self, d, port, secs, keys, lines="", more=()):
        if not (d / "user.cfg").exists(): self.config(d, f"PREDICT_OBJECTS 1\nPING_CHARITY 300\nBOOKMARK_0_ADDRESS 127.0.0.1\nBOOKMARK_0_PORT {port}\n{lines}")
        exe = Path(shutil.copy(self.exe, d / "rcl.exe"))
        return Hidden([exe, "--shot", d / "end.bmp", secs, *more, "--script", keys], d, self.env(d))
    def join(self, d, port, secs): return self.online(d, port, secs, "0.05 k13;0.15 n13;0.4 k13;0.5 n13;0.7 k13;0.8 n13;1 k38;1.05 n38;1.2 k38;1.25 n38;1.4 k13;1.5 n13;1.7 k40;1.75 n40;1.9 k40;1.95 n40;2.1 k13;2.2 n13", more=["--menu"])
    def list(self, d, secs): return self.online(d, 0, secs, "0.05 k13;0.15 n13;1 k13;1.1 n13;1.3 k13;1.4 n13;1.6 k13;1.7 n13", "MASTER_SERVER 127.0.0.1:4640\n", ["--menu"])
    def ride(self, d, port, secs):
        self.config(d, f"ARMAGETRON_VSYNC 2\nSWAP_MODE 0\nWINDOW_SIZE 1280 x 720\nPREDICT_OBJECTS 1\nPING_CHARITY 300\nMAX_FPS {FPS}\n")
        exe = Path(shutil.copy(self.exe, d / "rcl.exe"))
        return Hidden([exe, f"127.0.0.1:{port}", "--trace", d / "trace"], d, self.env(d))

class Modern(Rcl):
    "with the plugin Modern UI; its menus start a game with the same keys"
    own = Rcl.own + "RCL_PLUGINS_ON modern-ui\n"
    def config(self, d, lines=""):
        super().config(d, lines)
        shutil.copytree(plugins() / "modern-ui", d / "plugins" / "modern-ui", dirs_exist_ok=True)

class Original(Client):
    name = "original"; own = ""
    def __init__(self): self.dir = KIT / "client"; self.exe = self.dir / "original.exe"
    # the installed folder of the official 0.2.9.1.0: our own build brings bigger libraries along, 18 MB in all
    def size(self): return 7.76
    def go(self, d, env):
        return Hidden([self.exe, "-window", "--userconfigdir", d, "--vardir", d, "--datadir", self.dir / "data", "--configdir", self.dir / "data" / "config"], self.dir, {**self.env(d), "REFOUT": d.as_posix(), **env})
    def speed(self, d, ais, fps=0):
        self.config(d, f"ARMAGETRON_VSYNC 2\nARMAGETRON_VSYNC_LAST 2\nSWAP_MODE 0\nSP_NUM_AIS {ais}\n{ALONE}")
        return self.go(d, {"REFBENCH": (d / "marks").as_posix(), "REFSCRIPT": "1.5 k13;2 k13;2.4 k274;2.8 k13", **({"REFFPS": fps} if fps else {})})
    def join(self, d, port, secs):
        if not (d / "user.cfg").exists(): self.config(d, f"PREDICT_OBJECTS 1\nPING_CHARITY 300\nBOOKMARK_0_ADDRESS 127.0.0.1\nBOOKMARK_0_PORT {port}\nBOOKMARK_0_NAME x\n")
        return self.go(d, {"REFSCRIPT": f"1.5 k13;2 k13;2.4 k13;2.8 k273;3 k273;3.2 k13;3.5 k274;3.7 k274;3.9 k13;{secs} x0"})
    def list(self, d, secs):
        if not (d / "user.cfg").exists(): self.config(d)
        (d / "master.srv").write_text("ServerBegin\nconnection  127.0.0.1\nport        4640\nmethod      0\nkey         0  \ntna         0\nname        Master Server 1\nServerEnd\n")
        return self.go(d, {"REFSCRIPT": f"1.5 k13;2 k13;2.4 k13;2.8 k13;{secs} x0"})
    def ride(self, d, port, secs):
        self.config(d, f"ARMAGETRON_VSYNC 2\nARMAGETRON_VSYNC_LAST 2\nSWAP_MODE 0\nPREDICT_OBJECTS 1\nPING_CHARITY 300\nBOOKMARK_0_ADDRESS 127.0.0.1\nBOOKMARK_0_PORT {port}\nBOOKMARK_0_NAME x\n")
        return self.go(d, {"REFFPS": FPS, "REFTRACE": (d / "trace").as_posix(), "REFSCRIPT": f"1.5 k13;2 k13;2.4 k13;2.8 k273;3 k273;3.2 k13;3.5 k274;3.7 k274;3.9 k13;{secs} x0"})
ALONE = "SHOW_FPS 1\nSP_AUTO_AIS 0\nSP_MIN_PLAYERS 0\nSP_TEAMS_MIN 1\nSP_SIZE_FACTOR 2\n" # a large arena, so that the bike is still alive when the keys are timed

# ---- the measurements; each gives {client: {row: value or list of values}}

def helper(*a): return subprocess.Popen([sys.executable, *map(str, a)], stdout=subprocess.PIPE, text=True, creationflags=0x08000000)
class Server:
    def __init__(self, d):
        c = d / "server" / "config"; c.mkdir(parents=True); (d / "server" / "var").mkdir()
        (c / "server_info.cfg").write_text("SERVER_NAME bench\n")
        (c / "settings_custom.cfg").write_text("SERVER_IP 127.0.0.1\nSERVER_PORT 4610\nTALK_TO_MASTER 0\nNUM_AIS 7\nMIN_PLAYERS 0\nLIMIT_TIME 100\nSIZE_FACTOR -3\nCYCLE_WALLS_LENGTH 60\nCYCLE_RUBBER 5\nCYCLE_EXPLOSION_RADIUS 4\n")
        s = KIT / "server"; q = lambda n: str(s / "data" / n)
        self.p = subprocess.Popen([s / "original.exe", "--datadir", s / "data", "--configdir", q("config"), "--resourcedir", q("resource"), "--userdatadir", d / "server", "--vardir", d / "server" / "var"],
                                  cwd=s, stdin=subprocess.DEVNULL, stdout=open(d / "server.log", "w"), stderr=subprocess.STDOUT, creationflags=0x08000000)
        MINE.add(self.p.pid); time.sleep(3)
    def stop(self): self.p.kill(); self.p.wait()

def alone(c, d, ais, fps=0, card=None):
    p = c.speed(d, ais, fps); marks = d / "marks"; end = now() + 30; mem = 0
    while now() < end and not p.over():
        time.sleep(.05); mem = max(mem, p.memory())
        if marks.exists() and "end" in marks.read_text().split(): break
    p.stop(); m, keys, r = {}, [], {}
    for l in marks.read_text().splitlines():
        w = l.split()
        if w[0] == "key": keys.append(float(w[1]))
        elif w[0] in ("first", "arena"): m[w[0]] = float(w[1])
        elif w[0] == "frames": r["fps"] = float(w[3])
        elif w[0] == "keys" and int(w[1]) >= 15: r["picture"] = float(w[3])
    r["start"] = m["first"] - p.t0 * 1000; r["load"] = m["arena"] - max(k for k in keys if k < m["arena"]); r["memory"] = mem
    if card is not None: r["card"] = [v for t, v in card if m["arena"] / 1000 + 4.3 < t < m["arena"] / 1000 + 10.3]
    return r

def alive(c, d, ais):
    "again if somebody ran the bike over before the keys were timed"
    for n in "abcdef":
        r = alone(c, d / n, ais)
        if "picture" in r: return r
    raise SystemExit(f"{c.name} died six times in a row")

def speed(clients, d):
    out = {}
    for c in clients:
        a, b = alive(c, d / c.name / "1", 1), alive(c, d / c.name / "15", 15)
        out[c.name] = {"size": c.size(), "start": a["start"], "memory": a["memory"], **{f"{k}_{n}": v[k] for n, v in ((1, a), (15, b)) for k in ("load", "fps", "picture")}}
    return out

def card(clients, d):
    out = {}
    for c in clients:
        smi = subprocess.Popen(["nvidia-smi", "--query-gpu=utilization.gpu,clocks.gr,power.draw", "--format=csv,noheader,nounits", "-lms", "200"], stdout=subprocess.PIPE, text=True, creationflags=0x08000000); MINE.add(smi.pid)
        got = []; threading.Thread(target=lambda: [got.append((now(), [float(x) for x in l.split(",")])) for l in smi.stdout if l.count(",") == 2], daemon=True).start()
        r = alone(c, d / c.name, 1, FPS, got); smi.kill()
        if abs(r["fps"] - FPS) > 6: raise SystemExit(f"{c.name} ran at {r['fps']:.0f} frames a second, not {FPS}")
        out[c.name] = {n: follow.pc([v[i] for v in r["card"]], .5) for i, n in enumerate(("card_busy", "card_clock", "card_watts"))}
    return out

def servers(clients, d):
    out = {}
    for c in clients:
        got = []
        for n in (1, 2): # the second start finds the list of the first
            m = helper(HERE / "master.py", d / f"{c.name}{n}.log", 15); p = c.list(d / c.name, 12); got.append([float(x) for x in m.communicate()[0].split()]); p.stop()
        out[c.name] = {"list_first": got[0][0], "list_answers": got[0][2], "list_again": got[1][2]}
        if max(out[c.name].values()) > 100: raise SystemExit(f"{c.name} did not show every server: {got}")
    return out

def join(clients, d):
    out = {}
    for c in clients:
        s = Server(d / c.name); m = helper(HERE / "relay.py", d / c.name / "log", 4702, 4610, 11, 40, 0, 0); p = c.join(d / c.name, 4702, 9.5); m.communicate(); p.stop(); s.stop(); f = {}
        for l in open(d / c.name / "log.x"): w = l.split(); f.setdefault(w[1] + w[2], float(w[0]))
        out[c.name] = {"join_world": f["<28"] - f["^11"], "join_bike": f["<320"] - f["^11"]}
    return out

def online(clients, d, secs, loss, drop):
    s = Server(d); r = {}; seed = random.Random(7); ride = []
    lines = [helper(HERE / "relay.py", d / f"line{n}", 4711 + n, 4610, secs + 1, *LINE, loss, drop) for n in range(len(clients))]
    t = now(); progs = [c.ride(d / c.name, 4711 + n, secs) for n, c in enumerate(clients)]; keys = [[] for _ in clients]
    # one turn about every 0.8 seconds; the moment within a picture's 4 ms is left to chance
    gap = .4 if drop else .8; times = [(t + 7 + gap * n, [seed.random() * .1, .1 + seed.random() * .1]) for n in range(int((secs - 8) / gap))]
    th = threading.Thread(target=press, args=(progs, times, keys)); th.start(); th.join()
    for m in lines: m.communicate()
    for p in progs: p.stop()
    s.stop()
    for n, c in enumerate(clients): r[c.name] = follow.ride(d / c.name / "trace", str(d / f"line{n}"), keys[n])
    return r

def ride(clients, d):
    out = {}; pc = follow.pc
    for c, r in online(clients, d, 55, 1, 0).items():
        out[c] = {"key_turn": pc(r["key_turn"], .5), "key_turn_90": pc(r["key_turn"], .9), "diamond": pc(r["diamond"], .5), "ping": pc(r["ping"], .5), "walls": r["walls"],
                  **{n: pc(r[k], p) for n, k, p in (("others", "others", .5), ("others_90", "others", .9), ("others_99", "others", .99), ("own_90", "own", .9))}, "_turns": len(r["key_turn"])}
    return out

def loss(clients, d):
    return {c: {"lost_turn": follow.pc(r["turn_lost"], .5), "kept_turn": follow.pc(r["turn_way"], .5), "_turns": len(r["turn_lost"])} for c, r in online(clients, d, 55, 1, 3).items()}

def modern(clients, d):
    out = speed([Modern(c.exe) for c in clients if c.name == "rcl"], d)["rcl"]
    return {"rcl": {"m_" + k: v for k, v in out.items()}}

GROUPS = {"speed": speed, "modern": modern, "card": card, "list": servers, "join": join, "ride": ride, "loss": loss}

# ---- nobody is disturbed

LOCK = Path.home() / "rcl-cfg" / "rclva" / "harness" / "client-test.lock"
def tasks(): return subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, creationflags=0x08000000).stdout
def games():
    "games that are open and not ours"
    return [p for p in re.findall(r'"([^"]+)","(\d+)"', tasks()) if re.match(r"armagetron|retrocycles|rcl\b", p[0], re.I) and int(p[1]) not in MINE]
BUILDS = re.compile(r'"(cargo|rustc|cc1|cc1plus|gcc|g\+\+|ld|lto1|cl|link|msbuild|tsc)\.exe"', re.I)
def building(): return BUILDS.findall(tasks())
def free():
    g = games()
    if g: raise SystemExit(f"{g[0][0]} is open: stopped, nothing written")
class Quiet:
    "looks every two seconds, while something is measured, whether the PC is doing something else as well"
    def __enter__(self): self.end = threading.Event(); self.seen = None; self.th = threading.Thread(target=self.look, daemon=True); self.th.start(); return self
    def look(self):
        while not self.end.wait(2):
            if building(): self.seen = "a build ran"
            if games(): # somebody wants to play: gone at once
                for p in MINE: subprocess.run(["taskkill", "/f", "/pid", str(p)], capture_output=True, creationflags=0x08000000)
                LOCK.unlink(missing_ok=True); print("a game was opened: stopped, nothing written", flush=True); os._exit(1)
    def __exit__(self, *_): self.end.set(); self.th.join()
def measured(g, clients, d):
    "one run of a group; again if the PC was busy with something else"
    for n in range(1, 6):
        for _ in range(120):
            free()
            if not building(): break
            time.sleep(5)
        with Quiet() as q: r = GROUPS[g](clients, d / str(n))
        free()
        if not q.seen: return r
        print(f"{g}: {q.seen} meanwhile, thrown away and measured again", flush=True)
    raise SystemExit("the PC was never quiet: stopped, nothing written")
def lock():
    if not LOCK.parent.is_dir(): return
    held = lambda: LOCK.exists() and time.time() - LOCK.stat().st_mtime < 1200
    for n in range(400):
        if not held(): break
        if n == 0: print("waiting for another test:", LOCK.read_text().strip(), flush=True)
        time.sleep(3)
    else: raise SystemExit("another test holds the lock")
    def keep():
        while True: LOCK.write_text(f"benchmarks {datetime.datetime.now():%H:%M}\n"); time.sleep(60)
    LOCK.write_text("benchmarks\n"); atexit.register(lambda: LOCK.unlink(missing_ok=True)); threading.Thread(target=keep, daemon=True).start()

def build(commit):
    "the client from the commit alone, without what is being worked on"
    d = WORK / "source"; shutil.rmtree(d, ignore_errors=True); d.mkdir(parents=True)
    tarfile.open(fileobj=io.BytesIO(subprocess.check_output(["git", "archive", commit], cwd=ROOT))).extractall(d)
    env = {**os.environ, "CARGO_TARGET_DIR": str(WORK / "cargo"), "RUSTFLAGS": f"-C target-feature=+crt-static --remap-path-prefix={Path.home()}=~"}
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=d, env=env, check=True)
    return WORK / "cargo" / "release" / "rcl.exe"

# ---- the results

def verdict(better, a, b):
    "same: within 5%, or the runs of one lie among those of the other"
    if not better: return None
    m, n = follow.pc(a, .5), follow.pc(b, .5)
    if abs(m - n) <= .05 * max(abs(m), abs(n)) or min(a) <= max(b) and min(b) <= max(a): return "same"
    return "better" if (m < n) == (better == "lower") else "worse"

def shown(v, digits, unit): return f"{v:.{digits}f}" + (unit if unit == "%" else f" {unit}" if unit else "")
def table(res):
    o = []
    for g in res["groups"]:
        o += ["", f"**{g['title']}.** {g['conditions']}", "", "| | This client | Original | |", "|---|---|---|---|"]
        for r in g["rows"]: o.append(f"| {r['name']} | {shown(r['rcl'], r['digits'], r['unit'])} | {shown(r['original'], r['digits'], r['unit'])} | {r['result'] or ''} |")
    b = res["build"]
    return f"Build {b['commit'][:7]}, measured on {res['measured'][:10]}, {res['runs']} runs each, middle value. PC: {res['pc']}.\n\"Same\" means within 5%, or that the runs of both overlap." + "\n".join([""] + o) + "\n"

def write(res):
    (HERE / "results.json").write_text(json.dumps(res, indent=1) + "\n", encoding="utf-8", newline="\n")
    p = ROOT / "README.md"; t = p.read_bytes().decode(); a, b = "<!-- benchmarks -->", "<!-- end of benchmarks -->"
    if a in t: i, j = t.index(a) + len(a), t.index(b); nl = "\r\n" if "\r\n" in t else "\n"; p.write_bytes((t[:i] + ("\n" + table(res)).replace("\n", nl) + t[j:]).encode())

def pc_facts():
    q = "(Get-CimInstance Win32_Processor).Name; (Get-CimInstance Win32_VideoController | Select-Object -First 1).Name; (Get-CimInstance Win32_OperatingSystem).Caption"
    return ", ".join(re.sub(r"\((R|TM)\)| CPU @.*|Microsoft |NVIDIA |GeForce ", "", l).strip() for l in subprocess.check_output(["powershell", "-NoProfile", "-Command", q], text=True).splitlines() if l.strip())

def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--rcl"); a.add_argument("--commit", default="HEAD"); a.add_argument("--runs", type=int, default=3); a.add_argument("--only", default=",".join(GROUPS)); a.add_argument("--no-write", action="store_true"); a = a.parse_args()
    if not (KIT / "client" / "original.exe").exists(): raise SystemExit(f"no original in {KIT}: run build-original.sh first")
    free(); lock(); commit = subprocess.check_output(["git", "rev-parse", a.commit + "^{commit}"], cwd=ROOT, text=True).strip()
    exe = Path(a.rcl).resolve() if a.rcl else build(commit)
    clients = [Rcl(exe), Original()]; got = {c.name: {} for c in clients}; groups = a.only.split(","); last = WORK / "runs.json"
    shutil.rmtree(WORK / "work", ignore_errors=True)
    for n in range(1, a.runs + 1):
        for i, g in enumerate(groups):
            # neither always goes first
            r = measured(g, clients[::-1] if (i + n) % 2 else clients, WORK / "work" / f"{g}{n}")
            for c, v in r.items():
                for k, x in v.items(): got[c].setdefault(k, []).append(x)
            print(f"{datetime.datetime.now():%H:%M:%S} {g} {n}: " + " | ".join(f"{c} " + " ".join(f"{k}={x:.2f}" if x is not None else f"{k}=?" for k, x in v.items()) for c, v in r.items()), flush=True)
    b = exe.read_bytes()
    res = {"format": 1, "measured": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "runs": a.runs, "pc": pc_facts(),
           "build": {"commit": commit, "bytes": len(b), "sha256": hashlib.sha256(b).hexdigest()}, "original": {**SOURCE, "bytes": clients[1].exe.stat().st_size}, "groups": []}
    for g in groups:
        rows = []
        for k, (h, name, unit, better, digits) in ROWS.items():
            if h != g: continue
            x, y = got["rcl"][k], got["original"].get(k.removeprefix("m_"))
            if not y: print("no value of the original for", k); continue
            if None in x + y: print("no value for", k); continue
            rows.append({"id": k, "name": name, "unit": unit, "better": better, "digits": digits, "rcl": round(follow.pc(x, .5), 4), "original": round(follow.pc(y, .5), 4), "result": verdict(better, x, y), "rcl_runs": [round(v, 4) for v in x], "original_runs": [round(v, 4) for v in y]})
        res["groups"].append({"id": g, "title": TITLES[g], "conditions": CONDITIONS[g], "rows": rows})
    last.write_text(json.dumps(res, indent=1)); print(table(res))
    if a.no_write or len(groups) < len(GROUPS): print("results.json and the README are unchanged; these results are in", last)
    else: write(res)

if __name__ == "__main__": main()
