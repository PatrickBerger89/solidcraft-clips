"""Fait les images du plugin avec de vrais clips construits par lui et rendus par SolidCraft :

- les images de la liste « Pour » (plugins/clips/pictures/clip-tube.png, clip-planche.png,
  clip-cables.png), posées sur une carte claire (512 × 384, carte #f4f6f9, bord #c3cdd9) : le clip
  en bleu, debout sur sa patte, et ce qu'il tient en gris ; aucun texte, elles servent dans les
  deux langues ; toutes sans les traits des arêtes ;
- l'image de présentation (images/couverture.png) : des clips de tailles et de couleurs
  différentes, chacun avec son tube, sa planche ou ses câbles.

    python outils/images.py <solidcraft-cli> <paquet du plugin (dossier)> <dossier de travail>
"""
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

CLI, PACKAGE, WORK = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
ROOT = Path(__file__).resolve().parent.parent
W, H = 512, 384
CARD, EDGE = (0xF4, 0xF6, 0xF9), (0xC3, 0xCD, 0xD9)
GREY, BLUE = "#b4bec9", "#5aa8e6"
DEFAULTS = {"kind": "tube", "tube_d": 20.0, "board_t": 18.0, "depth": 15.0, "cable_d": 6.0, "cables": 3, "width": 12.0, "grip": 0.3}

# Chaque image de la liste : les réglages et la longueur de l'objet tenu.
PICTURES = {"clip-tube": ({}, 36), "clip-planche": ({"kind": "board"}, 36), "clip-cables": ({"kind": "cables"}, 36)}

# Chaque image de la liste « Fixation » : le clip de tube seul, sans l'objet.
MOUNTS = {"fixation-vis": {"mount": "screw"}, "fixation-colle": {"mount": "glue"}, "fixation-aucune": {"mount": "none"}}

# Chaque clip : ses réglages, sa place (x, y) sur la table, la longueur de l'objet et sa couleur.
SCENE = [
    ({"tube_d": 32, "width": 16, "wall": 3, "screw_d": 4}, -130, 55, 60, 0),
    ({"kind": "board", "board_t": 18, "depth": 20, "width": 16}, -40, 55, 50, 1),
    ({"kind": "cables", "cable_d": 8, "cables": 4, "width": 14}, 50, 55, 50, 2),
    ({"tube_d": 16, "mount": "glue"}, 135, 55, 45, 3),
    ({"kind": "cables", "cable_d": 5, "cables": 2, "mount": "glue", "width": 10}, -130, -55, 40, 4),
    ({"kind": "board", "board_t": 6, "depth": 12, "mount": "glue", "width": 14}, -55, -55, 45, 5),
    ({"tube_d": 25, "mount": "none", "width": 10}, 25, -55, 45, 6),
    ({"kind": "cables", "cable_d": 6, "cables": 6, "width": 12}, 120, -55, 45, 7),
]

# Des couleurs de filaments PLA courants.
COLOURS = ["#3a6fc4", "#c8372d", "#5aa469", "#f2c14e", "#f28c38", "#7b5ea7", "#2f9c95", "#e07aa0"]

# Le clip debout : son profil (le plan XY du dessin) passe dans le plan XZ, sa patte en bas.
STAND = [1, 0, 0, 0, 0, 0, -1, 0, 0, 1, 0, 0]


def darker(colour, f=0.82):
    v = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(c * f):02x}" for c in v)


def cli(*args):
    r = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{args[:3]}: {r.stderr or r.stdout}")
    return r.stdout


def build(cases):
    """Construit les clips avec le plugin (ses essais servent de recettes)."""
    plugin = WORK / "plugin"
    shutil.rmtree(plugin, ignore_errors=True)
    shutil.copytree(PACKAGE, plugin)
    tests = plugin / "tests"
    shutil.rmtree(tests, ignore_errors=True)
    tests.mkdir()
    for name, params in cases.items():
        (tests / f"{name}.json").write_text(json.dumps({"entry": "clip", "description": name, "params": params, "expect": {}}), encoding="utf-8")
    out = WORK / "dessins"
    shutil.rmtree(out, ignore_errors=True)
    cli("plugin", "test", plugin, "--out", out)
    return out


def bodies(design):
    ev = design.with_suffix(".eval.json")
    cli("eval", design, "--json-out", ev, "--quiet")
    return [b["name"] for b in json.loads(ev.read_text(encoding="utf-8"))["bodies"]]


def held(design, params, length):
    """Le même dessin, avec ce que le clip tient, en gris, le long de son épaisseur."""
    p = {**DEFAULTS, **params}
    w = p["width"]
    z0 = w / 2 - length / 2
    commands = []
    if p["kind"] == "board":
        t, d = p["board_t"], p["depth"]
        commands.append({"command": "solid.box", "params": {"length": t, "width": d + 12, "height": length, "corner": [-t / 2, 0.0, z0],
                                                             "operation": "new", "body_name": f"Objet {design.stem}"}})
    else:
        size = p["tube_d"] if p["kind"] == "tube" else p["cable_d"]
        n = 1 if p["kind"] == "tube" else p["cables"]
        ri = size / 2 - p["grip"]
        pitch = 2 * ri + p.get("wall", 2.5)
        for i in range(n):
            cx = (i - (n - 1) / 2) * pitch
            commands.append({"command": "solid.cylinder", "params": {"diameter": size - 2 * p["grip"], "height": length, "axis": "Z", "base": [round(cx, 4), 0.0, z0],
                                                                      "operation": "new", "body_name": f"Objet {design.stem} {i + 1}"}})
    script = WORK / f"{design.stem}-objet.json"
    script.write_text(json.dumps({"commands": commands}), encoding="utf-8")
    out = design.with_name(f"{design.stem}-objet.sc")
    cli("run", script, "--in", design, "--save", out, "--quiet")
    return out


def colour_of(name, colour):
    return GREY if name.startswith("Objet") else colour


def standing(designs, tag):
    """Une scène où chaque dessin est inséré debout à sa place : [(dessin, nom, x, y)]."""
    inserts = []
    for design, name, x, y in designs:
        m = list(STAND)
        m[3], m[7] = x, y
        inserts.append({"command": "component.insert_design", "params": {"path": str(design), "name": name, "to_matrix": m}})
    scene = WORK / f"{tag}.json"
    scene.write_text(json.dumps({"commands": inserts}), encoding="utf-8")
    saved = WORK / f"{tag}.sc"
    cli("run", scene, "--save", saved, "--quiet")
    return saved


def snapshot(design, raw, args, colours):
    """Rend le dessin sans les traits des arêtes : le moteur de capture les dessine toujours. Un
    second rendu, tout blanc, les montre seuls (un trait plus sombre que ce qui l'entoure) ; ces
    points prennent la couleur voisine dans le rendu en couleurs."""
    from PIL import ImageChops, ImageFilter
    cli("snapshot", design, "--out", raw, *args, *colours)
    white = raw.with_name(raw.stem + "-blanc.png")
    names = [c.split(":color=")[0] for c in colours[1::2]]
    cli("snapshot", design, "--out", white, *args, *sum((["--body", f"{n}:color=#ffffff"] for n in names), []))
    img = Image.open(raw).convert("RGBA")
    lum = Image.open(white).convert("RGBA")
    grey = lum.convert("L")
    around = grey.filter(ImageFilter.MaxFilter(5))
    edges = ImageChops.subtract(around, grey).point(lambda v: 255 if v > 28 else 0)
    edges = ImageChops.multiply(edges, img.getchannel("A").point(lambda v: 255 if v > 250 else 0))
    edges = edges.filter(ImageFilter.MaxFilter(3))
    # La couleur voisine : le rendu en couleurs dont les traits sont effacés, puis étalé.
    rgb = img.convert("RGB")
    fill = rgb.filter(ImageFilter.MedianFilter(7))
    rgb.paste(fill, (0, 0), edges)
    out = rgb.convert("RGBA")
    out.putalpha(img.getchannel("A"))
    out.save(raw)


def card(raw, out, scale):
    """Pose le rendu sur la carte, à l'échelle donnée."""
    img = Image.open(raw).convert("RGBA")
    img = img.crop(img.getbbox())
    img = img.resize((round(img.width * scale), round(img.height * scale)), Image.LANCZOS)
    s = 3  # carte dessinée en grand puis réduite, pour des bords nets
    big = Image.new("RGBA", (W * s, H * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((3 * s, 3 * s, (W - 3) * s, (H - 3) * s), radius=26 * s, fill=CARD + (255,), outline=EDGE + (255,), width=3 * s)
    base = big.resize((W, H), Image.LANCZOS)
    base.alpha_composite(img, ((W - img.width) // 2, (H - img.height) // 2))
    base.save(out)


def pictures():
    render({k: v[0] for k, v in PICTURES.items()}, {k: v[1] for k, v in PICTURES.items()}, {"target": [0, 0, 5], "yaw": -0.35, "pitch": 0.42, "distance": 150})
    render(MOUNTS, {}, {"target": [0, 0, 5], "yaw": -0.45, "pitch": 0.6, "distance": 150})


def render(cases, lengths, camera):
    """Les images d'une liste, toutes à la même échelle ; avec l'objet tenu s'il a une longueur."""
    designs = build(cases)
    raws = {}
    for name, params in cases.items():
        design = designs / f"{name}.sc"
        if name in lengths:
            design = held(design, params, lengths[name])
        scene = standing([(design, name, 0, 0)], f"{name}-scene")
        colours = []
        for b in bodies(design):
            colours += ["--body", f"{b}:color={colour_of(b, BLUE)}"]
        raw = WORK / f"{name}-brut.png"
        snapshot(scene, raw, ["--width", 1200, "--height", 1200, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent", "--quality", "fine"], colours)
        raws[name] = raw
    boxes = [Image.open(r).getbbox() for r in raws.values()]
    scale = min(min((W - 60) / (b[2] - b[0]), (H - 50) / (b[3] - b[1])) for b in boxes)
    for name, raw in raws.items():
        out = ROOT / "plugins" / "clips" / "pictures" / f"{name}.png"
        card(raw, out, scale)
        print(out)


def cover():
    cases = {f"clip-{n + 1}": params for n, (params, *_) in enumerate(SCENE)}
    designs = build(cases)
    colours, placed, feet, seen = [], [], [], set()
    for n, (params, x, y, length, colour) in enumerate(SCENE):
        name = f"clip-{n + 1}"
        design = held(designs / f"{name}.sc", params, length)
        placed.append((design, name, x, y))
        for b in bodies(design):
            assert b not in seen, f"deux corps s'appellent {b} : changez une cote"
            seen.add(b)
            colours += ["--body", f"{b}:color={colour_of(b, COLOURS[colour])}"]
        # L'empreinte du clip et de son objet sur la table, pour l'ombre.
        p = {**DEFAULTS, **params}
        if p["kind"] == "board":
            half = p["board_t"] / 2 + 2.5 + (10 if p.get("mount", "screw") == "screw" else 0)
        else:
            size = p["tube_d"] if p["kind"] == "tube" else p["cable_d"]
            n_ = 1 if p["kind"] == "tube" else p["cables"]
            half = (n_ - 1) * (size - 0.6 + 2.5) / 2 + size / 2 + 2.5 + (10 if p.get("mount", "screw") == "screw" else 0)
        cy = y - p["width"] / 2
        feet.append({"command": "solid.box", "params": {"length": round(2 * half, 2), "width": round(length, 2), "height": 0.05,
                     "center": [x, round(cy, 2), 0.025], "operation": "new", "body_name": f"Ombre {n + 1}"}})
    saved = standing(placed, "scene")
    camera = {"target": [0, 0, 10], "yaw": 0.0, "pitch": 0.62, "distance": 430}
    size = ["--width", 3200, "--height", 2000, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent"]
    raw = WORK / "scene.png"
    snapshot(saved, raw, [*size, "--quality", "ultra"], colours)
    shadows = WORK / "ombres.json"
    shadows.write_text(json.dumps({"commands": feet}), encoding="utf-8")
    shade = WORK / "ombres.png"
    cli("snapshot", shadows, "--out", shade, *size, *sum((["--body", f"{f['params']['body_name']}:color=#000000"] for f in feet), []))
    # Les ombres : les empreintes, floues, sous les clips.
    from PIL import ImageFilter
    img = Image.open(raw).convert("RGBA")
    mask = Image.open(shade).convert("RGBA").getchannel("A").filter(ImageFilter.GaussianBlur(22))
    shadow = Image.new("RGBA", img.size, (40, 50, 65, 0))
    shadow.putalpha(mask.point(lambda v: round(v * 0.42)))
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    layer.alpha_composite(shadow)
    layer.alpha_composite(img)
    # Serrée sur les clips, avec une marge, sur un fond clair dégradé, en 1600 × 1000.
    layer = layer.crop(layer.getbbox())
    cw, chh = 1600, 1000
    k = min((cw * 0.9) / layer.width, (chh * 0.86) / layer.height)
    layer = layer.resize((round(layer.width * k), round(layer.height * k)), Image.LANCZOS)
    bg = Image.new("RGBA", (cw, chh))
    d = ImageDraw.Draw(bg)
    top, bottom = (0xF4, 0xF6, 0xF9), (0xD6, 0xDD, 0xE6)
    for y in range(chh):
        f = y / (chh - 1)
        d.line([(0, y), (cw, y)], fill=tuple(round(a + (b - a) * f) for a, b in zip(top, bottom)) + (255,))
    bg.alpha_composite(layer, ((cw - layer.width) // 2, (chh - layer.height) // 2))
    out = ROOT / "images" / "couverture.png"
    bg.convert("RGB").save(out)
    print(out)


if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    if "--couverture" not in sys.argv:
        pictures()
    cover()
