"""A line between a client and a server that behaves like the internet.

relay.py log listen target seconds ms jitter loss% [drop]
Every packet waits half of `ms` each way plus a random bit (exponential, `jitter` ms on average, at most six times that);
`loss`% of the packets, chosen by a fixed random seed, never arrive. With `drop` n, the first packet with every n-th new
turn is lost as well, so that enough turns are lost to say something about them.

log: what the server told about time, players and walls, for follow.py. log.x: every message with the time and
  ^ sent by the client   > handed to the server   v sent by the server   < handed to the client   x lost
"""
import ctypes, heapq, random, select, socket, struct, sys

F = ctypes.c_ulonglong(); G = ctypes.WinDLL("kernel32").GetSystemTimePreciseAsFileTime
def now(): G(ctypes.byref(F)); return F.value / 1e7 - 11644473600

def split(d):
    w = struct.unpack(">%dH" % (len(d) // 2), d[:len(d) // 2 * 2]); i = 0
    while i + 3 < len(w): k = w[i + 2]; yield w[i], w[i + 1], w[i + 3:i + 3 + k]; i += 3 + k

def main():
    log, xl = open(sys.argv[1], "w"), open(sys.argv[1] + ".x", "w")
    listen, target = int(sys.argv[2]), int(sys.argv[3])
    secs, ms, jit, loss = float(sys.argv[4]), float(sys.argv[5]) / 2000, float(sys.argv[6]) / 1000, float(sys.argv[7]) / 100
    drop = int(sys.argv[8]) if len(sys.argv) > 8 else 0
    a = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); a.bind(("127.0.0.1", listen))
    b = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); b.bind(("127.0.0.1", 0))
    for s in (a, b): s.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 20)
    r = random.Random(listen % 10); q = []; client = None; n = 0; t0 = now(); turns = set()
    while now() - t0 < secs:
        for s in select.select([a, b], [], [], .0005)[0]:
            try: d, f = s.recvfrom(65536)
            except OSError: continue
            t = now(); up = s is a; n += 1; lost = n > 40 and r.random() < loss
            for k, i, v in split(d):
                print("%.5f" % t, "^" if up else "v", k, i, *(v if k in (1, 24, 27, 28, 321) else ()), file=xl)
                if up and k == 321 and i not in turns:
                    turns.add(i); lost = lost or bool(drop) and len(turns) % drop == 0
                if not up and k in (24, 210, 320, 60, 240, 310, 22): print("%.5f" % t, k, i, *v, file=log)
            if up: client = f
            if lost:
                for k, i, v in split(d): print("%.5f" % t, "x", k, i, file=xl)
                continue
            heapq.heappush(q, (t + ms + (min(r.expovariate(1 / jit), 6 * jit) if jit else 0), n, up, d))
        while q and q[0][0] <= now():
            _, _, up, d = heapq.heappop(q); t = now()
            for k, i, v in split(d): print("%.5f" % t, ">" if up else "<", k, i, file=xl)
            try:
                if up: b.sendto(d, ("127.0.0.1", target))
                elif client: a.sendto(d, client)
            except OSError: pass

main()
