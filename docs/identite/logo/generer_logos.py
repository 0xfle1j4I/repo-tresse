"""Genere les pistes de logo de Tresse a partir de coordonnees exactes.

Formes de base uniquement : triangles equilateraux, losanges a 60 degres,
cercles, traits droits. Aucune mise a l'echelle non uniforme.
"""
import math
import sys
from pathlib import Path

OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)

# Palette A "Graphite et or" (Color Hunt 222831 393e46 ffd369 eeeeee), refonte du 2026-12-14 ;
# memes brins que l'interface (docs/visual-style.md).
INK = "#222831"     # graphite : fond sombre, texte sur fond clair
DEEP = "#393E46"    # ardoise
GOLD = "#FFD369"    # or : brin 1 sur fond sombre
SNOW = "#EEEEEE"    # neige : brin 2 sur fond sombre
STEEL = "#8FA3B8"   # bleu acier : brin 3 sur fond sombre
BRONZE = "#8A6500"  # brin 2 sur fond clair
SLATE = "#5B6E85"   # brin 3 sur fond clair
LIGHT = "#F4F4F5"   # fond clair
SOMBRE = (GOLD, SNOW, STEEL)
S3 = math.sqrt(3.0)


def f(v):
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def pts(points):
    return " ".join(f"{f(x)},{f(y)}" for x, y in points)


def poly(points, fill):
    return f'<polygon points="{pts(points)}" fill="{fill}"/>'


def shrink(points, s):
    """Reduction uniforme autour du centre de gravite (meme echelle en x et y)."""
    cx = sum(p[0] for p in points) / len(points)
    cy = sum(p[1] for p in points) / len(points)
    return [(cx + (x - cx) * s, cy + (y - cy) * s) for x, y in points]


def svg(body, title, view=256, bg=None):
    tile = f'<rect width="{view}" height="{view}" fill="{bg}"/>' if bg else ""
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view} {view}" '
        f'role="img" aria-labelledby="t"><title id="t">{title}</title>{tile}{body}</svg>\n'
    )


# --- Piste C : triangle de morceaux (9 triangles equilateraux) -------------------------
PINWHEEL = {(0, 0): 0, (0, 1): 0, (0, 2): 1, (1, 1): 1, (2, 0): 2, (1, 0): 2}


def morceaux(a=72.0, gap=0.84, colors=SOMBRE, up_fill=DEEP, view=256, scheme="bands"):
    h = a * S3 / 2
    width = 3 * a
    x0 = (view - width) / 2
    y0 = (view - 3 * h) / 2 - h * 0.12  # leger rehaussement optique
    parts = []
    for r in range(3):
        for k in range(3 - r):
            tri = [
                (x0 + r * a / 2 + k * a, y0 + r * h),
                (x0 + r * a / 2 + (k + 1) * a, y0 + r * h),
                (x0 + r * a / 2 + k * a + a / 2, y0 + (r + 1) * h),
            ]
            idx = PINWHEEL[(r, k)] if scheme == "pinwheel" else (k + r) % 3
            parts.append(poly(shrink(tri, gap), colors[idx]))
        for k in range(2 - r):
            if up_fill is None:
                continue
            tri = [
                (x0 + r * a / 2 + (k + 1) * a, y0 + r * h),
                (x0 + r * a / 2 + k * a + a / 2, y0 + (r + 1) * h),
                (x0 + r * a / 2 + k * a + 3 * a / 2, y0 + (r + 1) * h),
            ]
            parts.append(poly(shrink(tri, gap), up_fill))
    return "".join(parts)


# --- Piste A : chevrons tresses (losanges a 60 degres) + pointe ---------------------------
def chevrons(a=40.0, gap=0.86, colors=SOMBRE, head=GOLD, view=256):
    h = a * S3 / 2
    e1 = (a, 0.0)
    e2 = (a / 2, h)   # vers le bas a droite
    e3 = (-a / 2, h)  # vers le bas a gauche
    total = 3 * h + 3 * a * S3 / 2
    cx = view / 2
    top = (view - total) / 2
    parts = []
    for i in range(3):
        c = (cx, top + (i + 1) * h)  # point bas commun des deux losanges
        p = (c[0] - e1[0] - e2[0], c[1] - e1[1] - e2[1])
        left = [p, (p[0] + e1[0], p[1]), c, (p[0] + e2[0], p[1] + e2[1])]
        q = (c[0] - e3[0], c[1] - e3[1])
        right = [q, (q[0] + e1[0], q[1]), (c[0] + e1[0], c[1]), c]
        col = colors[i % 3]
        parts.append(poly(shrink(left, gap), col))
        parts.append(poly(shrink(right, gap), col))
    yb = top + 3 * h
    side = 3 * a
    tri = [(cx - side / 2, yb), (cx + side / 2, yb), (cx, yb + side * S3 / 2)]
    parts.append(poly(shrink(tri, 0.93), head))
    return "".join(parts)


# --- Piste B : tresse de trois brins (mot de tresse s1 s2^-1 s1) + pointe -------------------
def brins(u=44.0, row=30.0, stroke=13.0, gapl=26.0, colors=SOMBRE, head=GOLD, view=256):
    word = [(0, True), (1, False), (0, True)]  # (position i, gauche par-dessus droite ?)
    xs = [view / 2 - u, view / 2, view / 2 + u]
    side = 2 * u + 30
    total = stroke / 2 + 10 + len(word) * row + 10 + side * S3 / 2
    y = (view - total) / 2 + stroke / 2
    order = list(colors)
    lines = []  # (couleur, liste de points)
    lead_end = y + 10
    for pos, col in enumerate(order):
        lines.append((col, [(xs[pos], y), (xs[pos], lead_end)], 1))
    y = lead_end
    for i, left_over in word:
        y2 = y + row
        a_col, b_col = order[i], order[i + 1]
        xa, xb = xs[i], xs[i + 1]
        mid = ((xa + xb) / 2, y + row / 2)
        seg_a = [(xa, y), (xb, y2)]
        seg_b = [(xb, y), (xa, y2)]
        over, under = ((a_col, seg_a), (b_col, seg_b)) if left_over else ((b_col, seg_b), (a_col, seg_a))
        (ux0, uy0), (ux1, uy1) = under[1]
        dx, dy = ux1 - ux0, uy1 - uy0
        n = math.hypot(dx, dy)
        gx, gy = dx / n * gapl / 2, dy / n * gapl / 2
        lines.append((under[0], [(ux0, uy0), (mid[0] - gx, mid[1] - gy)], 0))
        lines.append((under[0], [(mid[0] + gx, mid[1] + gy), (ux1, uy1)], 0))
        lines.append((over[0], over[1], 2))
        for k in range(3):
            if k not in (i, i + 1):
                lines.append((order[k], [(xs[k], y), (xs[k], y2)], 1))
        order[i], order[i + 1] = order[i + 1], order[i]
        y = y2
    tail = y + 10
    for pos, col in enumerate(order):
        lines.append((col, [(xs[pos], y), (xs[pos], tail)], 1))
    tri = [(view / 2 - side / 2, tail), (view / 2 + side / 2, tail), (view / 2, tail + side * S3 / 2)]
    parts = []
    for col, p, _ in sorted(lines, key=lambda l: l[2]):
        parts.append(
            f'<polyline points="{pts(p)}" fill="none" stroke="{col}" stroke-width="{f(stroke)}" '
            f'stroke-linecap="square" stroke-linejoin="miter"/>'
        )
    parts.append(poly(tri, head))
    return "".join(parts)


# --- Figure : anneaux borromeens = fermeture de la tresse (s1 s2^-1)^3 ----------------------
def borromeens(R=62.0, stroke=16.0, halo_w=30.0, halo=INK, colors=SOMBRE, view=256):
    """Fermeture de la tresse (s1 s2^-1)^3 : chaque paire d'anneaux est non liee, les trois le sont.

    Relation cyclique voulue : 0 par-dessus 1, 1 par-dessus 2, 2 par-dessus 0, aux deux croisements.
    """
    c0 = (view / 2, view / 2 + 4)
    d = R * 1.02
    rc = d / S3
    centers = [
        (c0[0] + rc * math.cos(math.radians(a)), c0[1] + rc * math.sin(math.radians(a)))
        for a in (-90, 30, 150)
    ]
    parts = []
    for i, (cx, cy) in enumerate(centers):
        parts.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(R)}" fill="none" stroke="{colors[i]}" stroke-width="{f(stroke)}"/>')

    def inter(i, j):
        (x1, y1), (x2, y2) = centers[i], centers[j]
        mx, my = (x1 + x2) / 2, (y1 + y2) / 2
        dd = math.hypot(x2 - x1, y2 - y1)
        hc = math.sqrt(R * R - (dd / 2) ** 2)
        nx, ny = -(y2 - y1) / dd, (x2 - x1) / dd
        return [(mx + nx * hc, my + ny * hc), (mx - nx * hc, my - ny * hc)]

    delta = (halo_w * 1.5 / 2) / R  # demi-ouverture de l'arc, en radians
    for over, under in ((0, 1), (1, 2), (2, 0)):
        cx, cy = centers[over]
        for x, y in inter(over, under):
            th = math.atan2(y - cy, x - cx)
            eps = 2.0 / R  # le trait colore depasse le halo de 2 unites de chaque cote

            def arc(a0, a1):
                p0 = (cx + R * math.cos(a0), cy + R * math.sin(a0))
                p1 = (cx + R * math.cos(a1), cy + R * math.sin(a1))
                return f"M{f(p0[0])},{f(p0[1])} A{f(R)},{f(R)} 0 0 1 {f(p1[0])},{f(p1[1])}"

            parts.append(f'<path d="{arc(th - delta, th + delta)}" fill="none" stroke="{halo}" stroke-width="{f(halo_w)}" stroke-linecap="butt"/>')
            parts.append(f'<path d="{arc(th - delta - eps, th + delta + eps)}" fill="none" stroke="{colors[over]}" stroke-width="{f(stroke)}" stroke-linecap="butt"/>')
    return "".join(parts)


CLAIR = (INK, BRONZE, SLATE)  # sur fond clair : l'or et la neige n'atteignent pas 3:1
TITRE = "Tresse : triangle de six morceaux en tourniquet"


def lockup(colors, ink_text):
    """Symbole + nom. Le texte reste un <text> : le vectoriser une fois Bricolage Grotesque installee."""
    sym = morceaux(up_fill=None, scheme="pinwheel", colors=colors)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 820 256" role="img" aria-labelledby="t">'
        f'<title id="t">Tresse</title>{sym}'
        f'<text x="268" y="176" font-family="\'Bricolage Grotesque\', \'Segoe UI\', system-ui, sans-serif" font-size="150" '
        f'font-weight="800" letter-spacing="-4.5" fill="{ink_text}">tresse</text></svg>\n'
    )


def mono():
    body = morceaux(up_fill=None, scheme="pinwheel", colors=("currentColor",) * 3)
    return svg(body, "Tresse, symbole monochrome")


def app_icon(view=256, radius=52):
    # Tuile carree aux coins arrondis (exception de Tresse, refonte 2026-12), symbole reduit
    # uniformement de 15 % et recentre.
    inner = morceaux(up_fill=None, scheme="pinwheel", a=61.0)
    tile = f'<rect width="{view}" height="{view}" rx="{radius}" fill="{INK}"/>'
    return svg(tile + inner, "Tresse, icone de l'application")


files = {
    "pistes/piste-a-chevrons.svg": svg(chevrons(), "Tresse, piste A : chevrons tressés"),
    "pistes/piste-a-chevrons-clair.svg": svg(chevrons(colors=CLAIR, head=DEEP), "Tresse, piste A, fond clair"),
    "pistes/piste-b-brins.svg": svg(brins(), "Tresse, piste B : trois brins tressés"),
    "pistes/piste-b-brins-clair.svg": svg(brins(colors=CLAIR, head=DEEP), "Tresse, piste B, fond clair"),
    "pistes/piste-c-morceaux.svg": svg(morceaux(up_fill=None, scheme="pinwheel"), "Tresse, piste C : triangle de morceaux"),
    "pistes/piste-c-morceaux-clair.svg": svg(morceaux(up_fill=None, scheme="pinwheel", colors=CLAIR), "Tresse, piste C, fond clair"),
    "tresse-symbole-sombre.svg": svg(morceaux(up_fill=None, scheme="pinwheel"), TITRE),
    "tresse-symbole-clair.svg": svg(morceaux(up_fill=None, scheme="pinwheel", colors=CLAIR), TITRE),
    "tresse-symbole-mono.svg": mono(),
    "tresse-icone-app.svg": app_icon(),
    "tresse-horizontal-sombre.svg": lockup(SOMBRE, SNOW),
    "tresse-horizontal-clair.svg": lockup(CLAIR, INK),
    "figures/borromeens-sombre.svg": svg(borromeens(), "Anneaux borroméens, fermeture de la tresse (s1 s2^-1)^3", bg=INK),
    "figures/borromeens-clair.svg": svg(borromeens(halo=LIGHT, colors=CLAIR), "Anneaux borroméens, fermeture de la tresse (s1 s2^-1)^3", bg=LIGHT),
}
for name, content in files.items():
    (OUT / name).parent.mkdir(parents=True, exist_ok=True)
    (OUT / name).write_text(content, encoding="utf-8")
    print(name, len(content.encode()), "octets")
