#!/usr/bin/env python3
"""Writes the benchmark files of the download page from tools/bench.

    python tools/bench-page.py OUT_FOLDER [--results tools/bench/results.json | --rows rows.json]

ORIGINAL.md becomes the conditions page, results.json the table. The folder goes to
<build folder>/benchmarks on the site's server; the page reads it from there, no deploy needed.
--rows takes a file with build, measuredOn, setup, rows and notes, for figures that did not come from run.py.
"""
import json, re, shutil, sys
from pathlib import Path

bench = Path(__file__).resolve().parent / "bench"
PC = "One PC with an RTX 3090, i9-10900K and Windows 11."
AGAINST = "The original is our own optimised build of Armagetron Advanced 0.2.9-sty+ct+ap. Other PCs will give other figures."


def plain(s):
    s = re.sub(r"\[([^\]]+)\]\((https?://[^)]+)\)", r"\1 (\2)", s)
    s = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", s)
    return re.sub(r"\*\*|`", "", s).strip()


def conditions(md):
    parts, cur = [], None
    def start(title):
        nonlocal cur
        cur = {"title": title, "text": [], "code": ""}; parts.append(cur)
    start("What the original is")
    joined = False
    for line in md.splitlines():
        if line.startswith("# "): continue
        if line.startswith("## "): start(plain(line[3:])); joined = False; continue
        if line.startswith("**Different from the official"): start("Different from the official Windows release"); line = "We " + line.split("**", 2)[2].strip().strip("():").replace("looked at:", "looked at") + "."
        if line == "What the hooks do in a test:": start("What our test code does in a test"); continue
        if line.startswith("    "): cur["code"] += line[4:] + "\n"; joined = False; continue
        if line.startswith("|"):
            cells = [plain(c) for c in line.strip("|").split("|")]
            if set("".join(cells)) <= set("- "): continue
            if "table" not in cur: cur["table"] = {"head": cells, "rows": []}
            else: cur["table"]["rows"].append(cells)
            continue
        if not line.strip(): joined = False; continue
        new = line.startswith("- ")
        text = line[2:] if new else line.strip()
        if joined and not new: cur["text"][-1] += " " + text
        else: cur["text"].append(text)
        joined = True
    for p in parts: p["text"] = [plain(t) for t in p["text"]]
    return parts


def from_results(r):
    show = lambda v, d, u: "not measured" if v is None else f"{v:.{d or 0}f} {u or ''}".strip()
    rows = [dict(group=f"{g['title']}. {g['conditions']}" if g.get("conditions") else g["title"], what=w["name"],
                 rcl=show(w["rcl"], w["digits"], w["unit"]), original=show(w["original"], w["digits"], w["unit"]), result=w["result"])
            for g in r["groups"] for w in g["rows"]]
    return dict(build=r["build"]["commit"][:8], measuredOn=r["measured"][:10], rows=rows, notes=[],
                setup=f"{PC} {r['runs']} runs each, middle value; same means within 5% or overlapping runs. {AGAINST}")


def main():
    out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
    kind, src = sys.argv[2:4]
    data = json.loads(Path(src).read_text("utf8"))
    if kind == "--results": data = from_results(data)
    files = [("original.patch", "Every change we made to the original's source."), ("build-original.sh", "Builds that original, and the test server.")]
    if kind == "--results": files += [("run.py", "Runs the tests."), ("results.json", "Every single run.")]
    data |= dict(setupLink="our own optimised build", conditions=conditions((bench / "ORIGINAL.md").read_text("utf8")),
                 files=[dict(name=n, about=a) for n, a in files])
    for n, _ in files: shutil.copy(src if n == "results.json" else bench / n, out / n)
    (out / "benchmarks.json").write_text(json.dumps(data, indent=1), "utf8", newline="\n")
    print(len(data["rows"]), "rows,", len(data["conditions"]), "parts,", [f["name"] for f in data["files"]])


if __name__ == "__main__":
    main()
