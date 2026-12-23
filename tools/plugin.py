"""For those who make plugins; PLUGINS.md is the guide.

plugin.py pack <folder>                     makes <id>.rclp beside the folder
plugin.py font <file.ttf> <folder> [weight] writes the font's three pictures to <folder>/textures (needs Pillow); weight: 300 to 700, for a font that has several in one file
plugin.py site                              the stand-in site for samples/sample-ranked, on this PC only
"""
import http.server, json, os, sys, zipfile


def pack(folder):
    info = json.load(open(os.path.join(folder, "plugin.json"), encoding="utf-8"))
    out = os.path.join(os.path.dirname(os.path.abspath(folder)), info["id"] + ".rclp")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for base, dirs, files in os.walk(folder):
            dirs[:] = sorted(d for d in dirs if not d.startswith("."))
            for f in sorted(files):
                if not f.startswith("."):
                    p = os.path.join(base, f)
                    # the same files always make the same package
                    e = zipfile.ZipInfo(os.path.relpath(p, folder).replace("\\", "/"), (2020, 1, 1, 0, 0, 0))
                    e.compress_type = zipfile.ZIP_DEFLATED
                    z.writestr(e, open(p, "rb").read())
    print(out)


def font(ttf, folder, weight=None):
    from PIL import Image, ImageDraw, ImageFont
    os.makedirs(os.path.join(folder, "textures"), exist_ok=True)

    def sheet(name, size, w, h, first):
        """Letters in cells of w by h, 16 in a row, white with the shape in the alpha."""
        big = 200
        while big > 4:
            f = ImageFont.truetype(ttf, big)
            if weight:
                f.set_variation_by_axes([int(weight)])
            up, down = f.getmetrics()
            if up + down <= h and max(f.getlength(c) for c in "MW@m") <= w * 1.02:
                break
            big -= 1
        a = Image.new("L", (size, size))
        for n in range(256):
            c, x, y = first + n, n % 16 * w, n // 16 * h
            if y + h > size or c > 255 or c < 32 or 127 <= c < 160:
                continue
            cell = Image.new("L", (w, h))
            ImageDraw.Draw(cell).text(((w - f.getlength(chr(c))) / 2, (h - up - down) / 2), chr(c), 255, f)
            a.paste(cell, (x, y))
        p = Image.new("RGBA", (size, size), (255, 255, 255, 0))
        p.putalpha(a)
        p.save(os.path.join(folder, "textures", name))

    sheet("font.png", 1024, 64, 128, 0)
    sheet("font_extra.png", 1024, 64, 128, 128)
    sheet("font_s.png", 1024, 40, 72, 32)


class Site(http.server.BaseHTTPRequestHandler):
    waiting = 0

    def answer(self, what):
        b = json.dumps(what).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        self.answer({"players": [{"name": "Example %d" % i, "rating": 2000 - i * 50} for i in range(1, 9)]})

    def do_POST(self):
        self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 65536))
        if self.path != "/queue":
            return self.answer({})
        Site.waiting += 1
        self.answer({"server": "127.0.0.1:4534"} if Site.waiting % 3 == 0 else {"waiting": "%d of 2" % (Site.waiting % 3)})


if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "pack":
        pack(a[1])
    elif len(a) in (3, 4) and a[0] == "font":
        font(*a[1:])
    elif a == ["site"]:
        http.server.ThreadingHTTPServer(("127.0.0.1", 8090), Site).serve_forever()
    else:
        sys.exit(__doc__)
