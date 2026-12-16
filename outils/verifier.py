"""Vérifie les clips des essais (solidcraft-cli plugin test --out DIR) contre un calcul à part :
le volume (l'aire du profil comptée sur une grille fine), l'encombrement, la place laissée à
l'objet (un tube, un câble ou une planche un peu plus petits n'y touchent rien, ceux de la vraie
taille le serrent) et l'ouverture (une cale un peu plus étroite y passe, un peu plus large non).

    python outils/verifier.py <cli> <dossier des essais>
"""
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

CLI, DIR = sys.argv[1], Path(sys.argv[2])
TESTS = Path(__file__).resolve().parent.parent / "plugins" / "clips" / "tests"
DEFAULTS = {"kind": "tube", "tube_d": 20.0, "board_t": 18.0, "depth": 15.0, "cable_d": 6.0, "cables": 3, "width": 12.0,
            "wall": 2.5, "grip": 0.3, "mount": "screw", "screw_d": 3.5}
# Les règles du plugin, redites ici.
OPEN, SCREW_PLAY, HEAD_PLAY, MARGIN, CHAMFER, PAD_INSET = 0.8, 0.3, 0.4, 1.0, 1.0, 0.25
STEP = 0.01


def case(name):
    c = json.loads((TESTS / f"{name}.json").read_text(encoding="utf-8"))
    p = {k[:-3] if k.endswith("_en") else k: v for k, v in c["params"].items() if k != "lang"}
    return {**DEFAULTS, **p}


def geometry(p):
    g = {"w": p["wall"], "W": p["width"], "kind": p["kind"]}
    w, s = p["wall"], p["grip"]
    head = 2 * p["screw_d"] + HEAD_PLAY
    tab = head + 2 * MARGIN
    if p["kind"] == "board":
        g["gap"] = p["board_t"] - s
        g["d"] = p["depth"]
        g["ch"] = min(CHAMFER, w / 2, p["depth"] / 3)
        span = g["gap"] + 2 * w
        g["half"] = span / 2 + (tab if p["mount"] == "screw" else 0)
        g["box"] = ([-g["half"], -w], [g["half"], g["d"]])
        g["top"] = 0.0
    else:
        size = p["tube_d"] if p["kind"] == "tube" else p["cable_d"]
        n = 1 if p["kind"] == "tube" else p["cables"]
        ri = size / 2 - s
        ro, rm = ri + w, ri + w / 2
        pitch = 2 * ri + w
        g.update(size=size, ri=ri, ro=ro, rm=rm, centers=[(i - (n - 1) / 2) * pitch for i in range(n)], opening=OPEN * size)
        g["sin"] = (g["opening"] + w) / (2 * rm)
        g["mouth"] = rm * math.sqrt(1 - g["sin"] ** 2)
        span = 2 * g["centers"][-1] + 2 * ro
        g["base_half"] = {"screw": span / 2 + tab, "glue": span / 2 - PAD_INSET * ro}.get(p["mount"])
        x = max(span / 2, g["base_half"] or 0)
        g["box"] = ([-x, -ro], [x, g["mouth"] + w / 2])
        g["top"] = -ri
    g["holes"] = [-(span / 2 + tab / 2), span / 2 + tab / 2] if p["mount"] == "screw" else []
    r, R = (p["screw_d"] + SCREW_PLAY) / 2, head / 2
    hc = R - r
    g["sink"] = math.pi * r * r * w + math.pi * hc / 3 * (R * R + R * r + r * r) - math.pi * r * r * hc
    return g


def area(g):
    if g["kind"] == "board":
        # La base (avec ses pattes), les deux bras, moins les deux chanfreins.
        return 2 * g["half"] * g["w"] + 2 * g["w"] * g["d"] - g["ch"] ** 2
    (x0, y0), (x1, y1) = g["box"]
    xs = np.arange(x0 - 1 + STEP / 2, x1 + 1, STEP)
    ys = np.arange(y0 - 1 + STEP / 2, y1 + 1, STEP)
    X, Y = np.meshgrid(xs, ys)
    inside = np.zeros_like(X, dtype=bool)
    a = math.asin(g["sin"])
    right, left = math.pi / 2 - a, math.pi / 2 + a
    for cx in g["centers"]:
        r = np.hypot(X - cx, Y)
        t = np.arctan2(Y, X - cx)
        inside |= (r >= g["ri"]) & (r <= g["ro"]) & ~((t > right) & (t < left))
        for ang in (right, left):
            inside |= np.hypot(X - cx - g["rm"] * math.cos(ang), Y - g["rm"] * math.sin(ang)) <= g["w"] / 2
    if g["base_half"]:
        inside |= (np.abs(X) <= g["base_half"]) & (Y >= -g["ro"]) & (Y <= -g["ri"])
    return inside.sum() * STEP * STEP


fails = 0


def check(label, got, want, tol):
    global fails
    ok = abs(got - want) <= tol
    fails += not ok
    print(f"  {'ok ' if ok else 'ÉCHEC'} {label} : {got:.3f} (attendu {want:.3f} ± {tol:.3f})")


def overlaps(design, objects, tag):
    """Pour chaque objet ajouté seul au dessin, le volume qu'il partage avec le clip, en mm³."""
    found = []
    for i, cmds in enumerate(objects):
        path = DIR / f"_{tag}{i}.json"
        path.write_text(json.dumps({"commands": cmds + [{"command": "inspect.interference", "params": {}}]}), encoding="utf-8")
        out = DIR / f"_{tag}{i}.out.json"
        r = subprocess.run([CLI, "run", str(path), "--in", str(design), "--results", "--quiet", "--json-out", str(out)], capture_output=True, text=True, encoding="utf-8")
        if r.returncode:
            raise SystemExit(f"{design}: {r.stderr}")
        res = json.loads(out.read_text(encoding="utf-8"))
        steps = res if isinstance(res, list) else res["results"]
        total = 0.0
        for s in steps:
            s = s.get("result", s) if isinstance(s, dict) else s
            if isinstance(s, dict) and "interferences" in s:
                total = sum(x["volume_mm3"] for x in s["interferences"])
        found.append(total)
    return found


def rods(g, r):
    return [{"command": "solid.cylinder", "params": {"radius": r, "height": g["W"] + 2, "base": [cx, 0, -1], "axis": [0, 0, 1], "operation": "new", "name": f"objet {i}"}}
            for i, cx in enumerate(g["centers"])]


def block(x0, x1, y0, y1, g):
    return [{"command": "solid.box", "params": {"length": x1 - x0, "width": y1 - y0, "height": g["W"] + 2, "corner": [x0, y0, -1], "operation": "new", "name": "cale"}}]


for design in sorted(DIR.glob("*.sc")):
    p = case(design.stem)
    print(design.stem)
    g = geometry(p)
    ev = DIR / f"{design.stem}.eval.json"
    r = subprocess.run([CLI, "eval", str(design), "--json-out", str(ev), "--quiet"], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{design.stem}: {r.stderr}")
    bodies = json.loads(ev.read_text(encoding="utf-8"))["bodies"]
    check("nombre de corps", len(bodies), 1, 0)
    b = bodies[0]
    want = area(g) * g["W"] - len(g["holes"]) * g["sink"]
    check("volume (mm³)", b["volume_mm3"], want, max(want * 2e-3, 1.0))
    (x0, y0), (x1, y1) = g["box"]
    lo, hi = b["bbox"]["min"], b["bbox"]["max"]
    check("largeur", hi[0] - lo[0], x1 - x0, 0.01)
    check("hauteur du profil", hi[1] - lo[1], y1 - y0, 0.01)
    check("bas", lo[1], y0, 0.01)
    check("épaisseur imprimée", hi[2] - lo[2], g["W"], 0.01)
    if g["kind"] == "board":
        h = g["gap"] / 2
        got = overlaps(design, [block(-h + 0.01, h - 0.01, 0.01, g["d"] + 5, g), block(-p["board_t"] / 2, p["board_t"] / 2, 0.01, g["d"] + 5, g)], "objet")
        check("planche un peu plus fine : rien ne touche", got[0], 0.0, 1e-6)
        check("planche de la vraie épaisseur : serrée", float(got[1] > 0.001), 1.0, 0)
    else:
        got = overlaps(design, [rods(g, g["ri"] - 0.01), rods(g, g["size"] / 2)], "objet")
        check("objets un peu plus fins : rien ne touche", got[0], 0.0, 1e-6)
        check("objets de la vraie taille : serrés", float(got[1] > 0.001), 1.0, 0)
        cx, o = g["centers"][0], g["opening"]
        got = overlaps(design, [block(cx - o / 2 + 0.02, cx + o / 2 - 0.02, 0, g["ro"] + 5, g), block(cx - o / 2 - 0.05, cx + o / 2 + 0.05, 0, g["ro"] + 5, g)], "bouche")
        check(f"ouverture de {o:.2f} mm : une cale plus étroite passe", got[0], 0.0, 1e-6)
        check("une cale plus large heurte les bouts", float(got[1] > 0.001), 1.0, 0)

print("Tout est bon." if not fails else f"{fails} échec(s).")
sys.exit(1 if fails else 0)
