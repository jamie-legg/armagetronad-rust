"""What a ride through relay.py says about a client: when its turns left and arrived, and where it drew the others."""
import bisect, math

def pc(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * p))] if v else None

def rd(w, i):
    "a number as the game sends it"
    t = w[i] | w[i + 1] << 16; m = (t & 0x1ffffff) / 2**25 * 2.0**(t >> 26)
    return -m if t & 0x2000000 else m

def truth(path):
    "every player's positions and the game time, as the server sent them"
    cyc, tim, timer = {}, [], None
    for l in open(path):
        f = l.split(); t = float(f[0]); k = int(f[1]); w = [int(x) for x in f[3:]]
        if k == 210 or k == 24 and w and w[0] == timer:
            if k == 210: timer = w[0]; j = 2
            else: j = 1
            if len(w) >= j + 4: tim.append((t, rd(w, j), rd(w, j + 2)))
        elif k == 320 or k == 24 and w and w[0] in cyc:
            if k == 320: cyc[w[0]] = []; j = 10
            else: j = 1
            if len(w) < j + 20: continue
            tm, dx, dy, x, y, v = [rd(w, j + 2 * n) for n in range(6)]; q = j + 16
            # time, place, direction, speed, alive, turns taken, place of the last turn
            cyc[w[0]].append((tm, x, y, dx, dy, v, w[j + 12], w[q], rd(w, q + 2), rd(w, q + 4)))
    return cyc, tim

def at(s, times, g):
    "where the server had a player at game time g: between two of its messages, round the corner if there was one"
    k = bisect.bisect_right(times, g) - 1
    if k < 0 or k + 1 >= len(s): return None
    a, b = s[k], s[k + 1]
    if not a[6] or b[0] - a[0] > 1.6: return None
    u = (g - a[0]) / max(b[0] - a[0], 1e-6)
    if b[7] == a[7]: return a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u
    if b[7] != a[7] + 1: return None
    c = b[8], b[9]; d1 = math.hypot(c[0] - a[1], c[1] - a[2]); d2 = math.hypot(b[1] - c[0], b[2] - c[1]); f = u * (d1 + d2)
    if f < d1: u = f / max(d1, 1e-6); return a[1] + (c[0] - a[1]) * u, a[2] + (c[1] - a[2]) * u
    u = (f - d1) / max(d2, 1e-6); return c[0] + (b[1] - c[0]) * u, c[1] + (b[2] - c[1]) * u

def ride(trace, relay, keys):
    """trace: what the client drew, one player a line. relay: relay.py's log. keys: when a turn key was pressed."""
    r = {}; up, there, lost, order = {}, {}, set(), []
    for l in open(relay + ".x"):
        f = l.split()
        if len(f) < 4 or f[2] != "321": continue
        t, w, i = float(f[0]), f[1], int(f[3])
        if w == "^" and i not in up: up[i] = t; order.append((t, i))
        elif w == ">": there.setdefault(i, t)
        elif w == "x" and i in up and abs(t - up[i]) < 1e-4: lost.add(i)
    # each key with the first new turn after it and before the next key
    wait = []; T = [o[0] for o in order]
    for n, k in enumerate(keys):
        j = bisect.bisect_left(T, k)
        if j < len(T) and T[j] < min(k + .1, keys[n + 1] if n + 1 < len(keys) else 9e99): wait.append((T[j] - k) * 1000)
    r["key_turn"] = wait
    r["turn_way"] = [(there[i] - up[i]) * 1000 for i in up if i in there and i not in lost]
    r["turn_lost"] = [(there[i] - up[i]) * 1000 for i in up if i in there and i in lost]
    cyc, tim = truth(relay); T = [a[0] for a in tim]; times = {i: [a[0] for a in s] for i, s in cyc.items()}
    others, own, wall, dia, ping, jumps, last, seen = [], [], [], [], [], 0, {}, 0
    for l in open(trace):
        f = l.split()
        if f[0] == "K" or len(f) < 14 or not l.endswith("\n"): continue
        t, g = float(f[0]), float(f[1]); i, me = int(f[2]), f[3] == "1"; x, y, dx, dy, bx, by, ex, ey, p, lag = map(float, f[4:14])
        k = bisect.bisect_right(T, t) - 1
        if k < 0 or g < 1: continue
        ping.append(p * 1000)
        if not me:
            dia.append(lag * 1000)
            # is the wall behind a player drawn straight?
            if math.hypot(ex - bx, ey - by) > .5: wall.append(abs((ex - bx) * dy - (ey - by) * dx) / max(math.hypot(dx, dy), 1e-6) > .1)
        if i in cyc:
            q = at(cyc[i], times[i], g)
            if q: (own if me else others).append(math.hypot(x - q[0], y - q[1]))
        q = last.get(i)
        if q and me and .001 < t - q[0] < .1 and math.hypot(x - q[1], y - q[2]) > (t - q[0]) * 60 + .3: jumps += 1
        last[i] = t, x, y
    r.update(others=others, own=own, diamond=dia, ping=ping, walls=100 * sum(wall) / len(wall) if wall else None, own_jumps=jumps)
    return r
