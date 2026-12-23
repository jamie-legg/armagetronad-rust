"""Makes Modern UI's sounds from nothing: sums of sines and seeded noise. No recording is read or copied.
python tools/sounds.py plugins/modern-ui/sound"""
import math, random, struct, sys, wave
R = 22050
def save(name, s):
    with wave.open(f"{sys.argv[1]}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(R)
        w.writeframes(b"".join(struct.pack("<h", int(32767 * max(-1, min(1, x)))) for x in s))
def noise(n, soft, seed):
    r, y, o = random.Random(seed), 0.0, []
    for _ in range(n): y += (r.uniform(-1, 1) - y) * soft; o.append(y)
    return o
def tone(secs, f0, f1, fall, loud):
    p, o, n = 0.0, [], int(secs * R)
    for i in range(n):
        t = i / R; p += (f1 + (f0 - f1) * math.exp(-t * 40)) / R
        o.append(loud * min(1, t * 700) * math.exp(-t * fall) * min(1, (n - i) / 60) * (math.sin(2 * math.pi * p) + 0.25 * math.sin(4 * math.pi * p)))
    return o
save("menu_move", tone(0.045, 900, 760, 90, 0.16))
save("menu_choose", [a + b for a, b in zip(tone(0.11, 520, 660, 38, 0.2), [0.0] * 660 + tone(0.08, 990, 990, 45, 0.14) + [0.0] * R)])
save("turn", [a + 0.5 * b * math.exp(-i / R * 60) for i, (a, b) in enumerate(zip(tone(0.09, 340, 170, 42, 0.4), noise(R, 0.5, 1)))])
save("spark", [x * math.exp(-i / R * 26) for i, x in enumerate(noise(int(0.14 * R), 0.85, 2))])
n = int(0.9 * R); lo, hi = noise(n, 0.05, 3), noise(n, 0.35, 4)
save("explosion", [min(1, (n - i) / 400) * math.tanh(2.6 * a * math.exp(-i / R * 4.5) + 0.7 * b * math.exp(-i / R * 16) + 0.7 * math.sin(2 * math.pi * 62 * i / R * math.exp(-i / R * 0.8)) * math.exp(-i / R * 7)) for i, (a, b) in enumerate(zip(lo, hi))])
# one second of whole waves only, so the loop has no seam
save("engine", [0.22 * sum(math.sin(2 * math.pi * f * i / R + k) * a for k, (f, a) in enumerate([(55, 1), (110, .6), (111, .3), (165, .35), (220, .22), (222, .15), (330, .1), (440, .05)])) * (1 + 0.12 * math.sin(2 * math.pi * 4 * i / R)) for i in range(R)])
