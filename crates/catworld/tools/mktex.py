#!/usr/bin/env python3
"""Builds assets/world/*.jpg, the shared texture layers of the neighbourhood.

  python3 -I mktex.py <folder with extracted scans> <assets/world>

Every layer is 512x512 and tiles. Three strips are written, one row of 512 px per layer:
  col.jpg  colour (sRGB)
  nrm.jpg  normal x, normal y (both along +u and +v, v pointing down the picture), roughness
  ext.jpg  height or leaf opacity, ambient occlusion, thickness (leaves: how little light gets through)
Scans come from CC0 packs (see assets/CREDITS.md); the rest is made here with numpy, seeded.
"""
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter
N = 512
src, out = sys.argv[1], sys.argv[2]
yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)

def load(p): return np.asarray(Image.open(f'{src}/{p}').convert('RGB').resize((N, N), Image.LANCZOS), np.float32) / 255
def lin(c): return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
def srgb(c): c = np.clip(c, 0, 1); return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)
def lum(c): return c @ np.array([.2126, .7152, .0722], np.float32)
def smooth(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def noise(seed, lo, hi, beta=1.6, ax=1., ay=1.):
    """Periodic noise from filtered white noise; ax/ay stretch it."""
    r = np.random.default_rng(seed); f = np.fft.fft2(r.standard_normal((N, N)))
    fx = np.fft.fftfreq(N) * N * ax; fy = (np.fft.fftfreq(N) * N * ay)[:, None]; k = np.hypot(fx, fy)
    f *= np.where((k >= lo) & (k <= hi), np.maximum(k, 1e-3) ** -beta, 0); n = np.fft.ifft2(f).real
    return ((n - n.mean()) / n.std()).astype(np.float32)
def blur(h, s):
    k = np.fft.fftfreq(N); g = np.exp(-2 * (np.pi * s) ** 2 * (k[None] ** 2 + k[:, None] ** 2)); return np.fft.ifft2(np.fft.fft2(h) * g).real.astype(np.float32)
def normal(h, s):
    """h in pixels of height."""
    dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2 * s; dy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2 * s
    l = np.sqrt(dx * dx + dy * dy + 1); return np.stack([-dx / l, -dy / l], -1)
def cavity(h, s=6, k=1.): return np.clip(1 - k * np.maximum(blur(h, s) - h, 0), .25, 1)
def voronoi(seed, n):
    r = np.random.default_rng(seed); p = r.random((n, 2)) * N; d1 = np.full((N, N), 1e9, np.float32); d2 = d1.copy(); i1 = np.zeros((N, N), int)
    R = int(3.2 * N / np.sqrt(n)) + 2; oy, ox = np.mgrid[-R:R + 1, -R:R + 1]
    for i, (px, py) in enumerate(p):
        cx, cy = int(px), int(py); w = ((cy + oy) % N, (cx + ox) % N); d = np.hypot(cx + ox - px, cy + oy - py).astype(np.float32)
        a, b = d1[w], d2[w]; c = d < a; d2[w] = np.where(c, a, np.minimum(b, d)); i1[w] = np.where(c, i, i1[w]); d1[w] = np.where(c, d, a)
    return d1, d2, i1, r

def scan(name, metres, at=(0, 0), lap=.12):
    """One square metre of a Poly Haven scan that is `metres` wide, as a 512 px tile. Edges are cross-faded where it was cut."""
    def cut(k):
        im = Image.open(f'{src}/ph/{name}.{k}.jpg').convert('RGB'); n = int(im.width / metres + .5)
        if n >= im.width: return np.asarray(im.resize((N, N), Image.LANCZOS), np.float32) / 255
        m = int(N * lap); full = int(n * (1 + lap)); x, y = (int(a * im.width) for a in at); a = np.asarray(im.crop((x, y, x + full, y + full)).resize((N + m, N + m), Image.LANCZOS), np.float32) / 255
        for _ in range(2): w = smooth(0, 1, np.arange(m) / m)[:, None, None].astype(np.float32); a = np.concatenate([a[:m] * w + a[N:N + m] * (1 - w), a[m:N]], 0).transpose(1, 0, 2)
        return a
    return [cut(k) for k in ('diff', 'nor_gl', 'rough', 'disp', 'ao')]
def stretch(h): a, b = np.percentile(h, [2, 98]); return np.clip((h - a) / (b - a), 0, 1)
layers = []
def add(name, col, nxy, rough, height, ao, thick=None):
    one = lambda a: np.broadcast_to(np.asarray(a, np.float32), (N, N))
    layers.append((name, col, nxy, one(rough), one(height), one(ao), one(0 if thick is None else thick)))
def gl(n): return np.stack([n[..., 0] * 2 - 1, -(n[..., 1] * 2 - 1)], -1)
def neutral(c, mean=.5):
    """Greyish version with a mean linear brightness of `mean`, so vertex tints set the colour."""
    l = lin(c); m = l.reshape(-1, 3).mean(0); return srgb((l / m) * mean)
def flat(c, k):
    """Removes big blotches that would give the tile away."""
    l = lin(c); L = lum(l); return srgb(l * ((L.mean() / np.maximum(blur(L, 60), .02)) ** k)[..., None])

# --- Scans -------------------------------------------------------------------------------------
c, n, o = (load(f'wall.brick-red.{k}.png') for k in ('col', 'nrm', 'orm'))
l = lin(c); rows = np.minimum((np.arange(N) * 12 / N).astype(int), 11); m = np.array([l[rows == k].mean((0, 1)) for k in range(12)]); l = l * (l.mean((0, 1)) / m)[rows][:, None]  # courses equally bright: they get reshuffled
g = lum(l)[..., None]; c = srgb(g + (l - g) * .82)  # a little less orange
add('brick', c, gl(n), o[..., 1], o[..., 0], .4 + .6 * o[..., 0])
c, n, o = (load(f'wall.plaster-white.{k}.png') for k in ('col', 'nrm', 'orm'))
add('plaster', neutral(flat(c, .8)), gl(n) * 1.3, o[..., 1], np.clip(.5 + (lum(lin(c)) - .25) * 1.5, 0, 1), o[..., 0])
c, n, r, h, o = scan('clay_plaster', 2., (.2, .2)); g = noise(5, 6, 200, 1.1); q = neutral(flat(c, .8)); ql = lin(q); q = srgb(lum(ql)[..., None] * .75 + ql * .25)
add('clay', q, np.clip(gl(n) * 1.4 + normal(g, .10), -1, 1), np.clip(r[..., 0], .7, .95), .3 + .4 * stretch(h[..., 0]), o[..., 0])
c, n = load('wood-color.jpg'), load('wood-normal.jpg')
L = lum(lin(c)); add('wood', neutral(c), gl(n) * 1.4, .72 + .15 * (L < L.mean()), np.clip(L / L.max(), 0, 1), np.clip(.6 + L / L.mean() * .4, 0, 1))
c, n = load('grass-color.jpg'), load('grass-normal.jpg'); L = lum(lin(c))
add('grass', c, gl(n), .85, np.clip(L * 4, 0, 1), np.clip(.35 + L * 4, 0, 1))
c, n = load('ground-color.jpg'), load('ground-normal.jpg'); l = lin(flat(c, .5)); L = lum(l)
g = l * np.array([.62, .60, .55]); add('moss', srgb(g), gl(n), .92, np.clip(blur(L, 2) * 3, 0, 1), np.clip(.45 + L * 2.2, 0, 1))
c, n, r, h, o = scan('brown_mud', 1.3); l = lin(flat(c, .7)); l = l * np.array([1.22, .95, .70]) * .85
add('soil', srgb(l), gl(n) * 1.3, r[..., 0], stretch(h[..., 0]), o[..., 0])
c, n = load('paving-color.jpg'), load('paving-normal.jpg'); L = lum(lin(c)); gr = smooth(.0, .12, (c[..., 1] - np.maximum(c[..., 0], c[..., 2])))
hh = np.clip(blur(L, 1.5) * 2.6, 0, 1) * (1 - .6 * gr); add('setts', c, gl(n), .72 + .2 * gr, hh, np.clip(.45 + hh * .8, 0, 1))

c, n, r, h, o = scan('asphalt_02', 3., (.62, .15)); add('asphalt', srgb(lin(flat(c, .9)) * .62), gl(n) * 1.3, r[..., 0], stretch(h[..., 0]), o[..., 0])
c, n, r, h, o = scan('bark_brown_02', 1.); l = lin(flat(c, .85)); L = lum(l)[..., None]; add('bark', srgb((L + (l - L) * .7) * .95), gl(n) * 1.2, r[..., 0], stretch(h[..., 0]), np.clip(o[..., 0], 0, 1))

# --- Made here ---------------------------------------------------------------------------------
b = noise(40, 2, 60, 1.5, .5, 2.2); lent = np.zeros((N, N), np.float32); r = np.random.default_rng(41)
for _ in range(210):
    cx, cy, lw, lh = r.random() * N, r.random() * N, 5 + r.random() ** 2 * 60, 1.1 + r.random() * 2.2; dx = np.abs(xx - cx); dy = np.abs(yy - cy + 1.5 * np.sin(xx * .1 + cx)); dx = np.minimum(dx, N - dx); dy = np.minimum(dy, N - dy)
    lent = np.maximum(lent, smooth(1, .3, np.hypot(dx / lw, dy / lh)))
scar = np.zeros((N, N), np.float32)
for _ in range(5):
    cx, cy, q = r.random() * N, r.random() * N, 26 + r.random() * 30; dx = (xx - cx + N / 2) % N - N / 2; dy = (yy - cy + N / 2) % N - N / 2
    scar = np.maximum(scar, smooth(1, .25, np.hypot(dx / q, (dy + np.abs(dx) * .7) / (q * .42)) + .22 * noise(42, 6, 60, 1.2)))
base = np.array([.56, .53, .47]) * (1 + .09 * b[..., None]); peel = smooth(.5, 1.6, noise(43, 2, 26, 1.7, .45, 3.))[..., None]; base = base * (1 - .35 * peel) + np.array([.40, .27, .18]) * .35 * peel
dark = np.clip(lent * .75 + scar, 0, 1)[..., None]; hh = .5 + .08 * b - .22 * lent - .3 * scar + .12 * peel[..., 0] + .1 * scar * noise(34, 20, 230, .9, .8, 1.6)
add('birch', srgb(base * (1 - dark) + np.array([.035, .03, .026]) * dark), normal(hh * 9, 1.), .62 + .3 * dark[..., 0], np.clip(hh, 0, 1), np.clip(1 - .5 * dark[..., 0], 0, 1))

# --- Leaves: a 2x2 sheet of twigs per species, each drawn leaf by leaf ----------------------------
SS = 2; M = 256 * SS
def outline(kind, t, side):
    """Half width of a leaf at t (0 stalk .. 1 tip) as a fraction of its length."""
    if kind == 'apple': return .36 * np.sin(np.pi * t ** .82) ** .8 * (1 + .05 * np.sin(t * 85 + side))
    if kind == 'birch_leaf': return .43 * np.clip(np.minimum(t * 4.2, 1), 0, 1) ** .6 * (1 - t) ** .78 * (1 + .12 * np.sin(t * 70 + side) + .05 * np.sin(t * 23))
    if kind == 'privet': return .24 * np.sin(np.pi * t ** .95) ** .75
    if kind == 'ivy': return np.maximum(.52 * np.exp(-((t - .22) / .13) ** 2) * (t < .5), 0) * .9 + .30 * np.clip(1 - t, 0, 1) ** .8 * smooth(0, .12, t)
    return .52 * np.clip(t * 1.5, 0, 1) ** 1.1 * np.sqrt(np.clip(1 - np.clip((t - .62) / .38, 0, 1) ** 2, 0, 1))  # clover
def leaf(buf, kind, bx, by, ang, L, z, tint, r):
    x0, x1, y0, y1 = (int(v) for v in (max(bx - L * 1.1, 0), min(bx + L * 1.1, M), max(by - L * 1.1, 0), min(by + L * 1.1, M)))
    if x1 <= x0 or y1 <= y0: return
    Y, X = np.mgrid[y0:y1, x0:x1].astype(np.float32); dx, dy = X - bx, Y - by; c, s = np.cos(ang), np.sin(ang); bend = r.uniform(-.25, .25)
    t = (dx * c + dy * s) / L; v = (-dx * s + dy * c) / L - bend * t * t; side = np.sign(v); W = outline(kind, np.clip(t, 0, 1), side)
    q = np.abs(v) / np.maximum(W, 1e-3); inside = (t > 0) & (t < 1) & (q < 1); stalk = (t > -.22) & (t <= .04) & (np.abs(v) < .014)
    if kind == 'ivy': slope = .9 + .5 * (np.abs(v) > .25)
    else: slope = 1.1
    vein = np.abs(((t - np.abs(v) * slope) * (7 if kind != 'privet' else 5)) % 1 - .5); vein = smooth(.40, .5, vein) * smooth(1, .5, q); mid = smooth(.022, .006, np.abs(v)); ve = np.maximum(mid, vein * .55)
    if kind == 'ivy': ve = np.maximum(mid, np.maximum(smooth(.03, .01, np.abs(np.abs(v) - t * 1.6 + .02)), vein * .3))
    fold = side * (.34 * (1 - mid)) ; nx_l = -.25 * (t - .4) ; ny_l = fold + side * .25 * q ** 3 - .22 * side * np.gradient(vein, axis=0)
    nx = nx_l * c - ny_l * s; ny = nx_l * s + ny_l * c
    B = buf[y0:y1, x0:x1]; m = inside | stalk; pale = tint * np.array([1.35, 1.25, 1.3]); shade = 1 - .10 * q ** 2
    colr = tint * (1 - ve[..., None]) + pale * ve[..., None]; colr = colr * (shade * (1 + .10 * np.sin(t * 9 + L)))[..., None]; edge = smooth(.86, 1, q)[..., None]; colr = colr * (1 - .18 * edge) + np.array([.12, .09, .03]) * .18 * edge
    if kind == 'ivy': colr = colr + (np.array([.13, .2, .09]) * (.55 * np.maximum(ve, smooth(.03, .0, np.abs(np.abs(v) - t * 1.6))))[..., None])
    colr = np.where(stalk[..., None] & ~inside[..., None], np.array([.13, .12, .045]), colr)
    # Leaves underneath get a soft contact shadow from this one.
    sh = smooth(1.5, .8, q) * (t > -.05) * (t < 1.08); B[..., 7] *= np.where(m, 1, 1 - .35 * sh)
    B[..., 0:3] = np.where(m[..., None], colr * z, B[..., 0:3]); B[..., 3] = np.where(m, nx, B[..., 3]); B[..., 4] = np.where(m, ny, B[..., 4]); B[..., 5] = np.where(m, 1, B[..., 5]); B[..., 6] = np.where(m, .25 + .5 * ve, B[..., 6]); B[..., 7] = np.where(m, z, B[..., 7])
def twig(buf, pts, w0, colr):
    im = Image.new('L', (M, M)); d = ImageDraw.Draw(im); n = len(pts)
    for i in range(n - 1): d.line([tuple(pts[i]), tuple(pts[i + 1])], fill=255, width=max(1, int(w0 * (1 - .7 * i / n))))
    m = np.asarray(im) > 127; buf[m, 0:3] = colr; buf[m, 3:5] = 0; buf[m, 5] = 1; buf[m, 6] = 1; buf[m, 7] = .8
def sheet(kind, seed, count, size, tintf, spread=.9, rough=.55):
    r = np.random.default_rng(seed); C = np.zeros((N, N, 8), np.float32)
    for q in range(4):
        buf = np.zeros((M, M, 8), np.float32); buf[..., 7] = 1; ang = -np.pi / 2 + r.uniform(-.1, .1); p = np.array([M / 2, M * .985]); pts = [p.copy()]; st = M * .9 / 24
        for i in range(22): ang += r.uniform(-.09, .09) + (-np.pi / 2 - ang) * .12; p = p + st * np.array([np.cos(ang), np.sin(ang)]); pts.append(p.copy())
        todo = []
        sub = []
        for i in range(3, 20, 3):  # side shoots
            s = 1 if (i // 3) % 2 else -1; a = -np.pi / 2 + s * r.uniform(.6, 1.05); L = M * r.uniform(.2, .36) * (1 - i / 34); o = pts[i]; sh = [o + np.array([np.cos(a), np.sin(a)]) * L * k / 6 + np.array([0, -1]) * L * .04 * k * k / 6 for k in range(7)]; sub.append(sh)
            for k in range(count): t = (k + 1) / count; q0 = sh[min(6, int(t * 6))]; todo.append((q0, a + (1 if k % 2 else -1) * r.uniform(.4, 1.1) * spread * (1 if k < count - 1 else 0)))
        for i in range(2, 23, 2): todo.append((pts[i], -np.pi / 2 + (1 if i % 4 else -1) * r.uniform(.5, 1.15) * spread))
        todo.append((pts[-1], -np.pi / 2 + r.uniform(-.3, .3)))
        order = r.permutation(len(todo)); half = len(order) // 2
        for j, k in enumerate(order):
            if j == half:
                twig(buf, pts, 5 * SS / 2, np.array([.10, .075, .045]));  [twig(buf, s, 3 * SS / 2, np.array([.12, .09, .05])) for s in sub]
            (o, a) = todo[k]; L = M * size * r.uniform(.72, 1.15); leaf(buf, kind, o[0], o[1], a, L, .62 + .38 * j / len(order), tintf(r), r)
        a = buf[..., 5]; im = buf.reshape(256, SS, 256, SS, 8); w = im[..., 5:6]; ws = w.sum((1, 3)); av = (im * w).sum((1, 3)) / np.maximum(ws, 1e-3); av[..., 5] = ws[..., 0] / SS ** 2
        y, x = divmod(q, 2); C[y * 256:(y + 1) * 256, x * 256:(x + 1) * 256] = av
    # Bleed colour into the empty texels so that mip levels keep the leaf colour at the edges.
    a = C[..., 5:6]; f = C[..., [0, 1, 2, 3, 4, 6, 7]] * (a > .02); wgt = (a > .02).astype(np.float32); acc = f.copy(); aw = wgt.copy()
    for s in (2, 5, 12, 40): 
        bf = np.stack([blur(f[..., i], s) for i in range(7)], -1); bw = np.maximum(blur(wgt[..., 0], s), 0)[..., None]; hole = aw < .5; ok = hole & (bw > 1e-3); acc = np.where(ok, bf / np.maximum(bw, 1e-3), acc); aw = np.where(ok, 1, aw)
    add(kind, srgb(acc[..., 0:3]), np.clip(acc[..., 3:5], -.9, .9), rough, C[..., 5], np.clip(acc[..., 6], .3, 1), acc[..., 5])
def green(a, b, warm=.0):
    a, b = np.array(a), np.array(b)
    def f(r): t = r.random(); c = a * (1 - t) + b * t; return c * r.uniform(.82, 1.15) if r.random() > warm else np.array([.30, .20, .035]) * r.uniform(.7, 1.1)
    return f
sheet('apple', 60, 7, .125, green([.050, .088, .026], [.095, .140, .040], .02), rough=.5)
sheet('birch_leaf', 61, 8, .098, green([.080, .125, .030], [.130, .180, .045], .04), rough=.55)
sheet('privet', 62, 7, .125, green([.038, .072, .026], [.075, .122, .036], .0), rough=.38)
sheet('ivy', 63, 3, .25, green([.022, .058, .018], [.045, .095, .026], .0), rough=.36)

# --- Small things on the ground: dead leaf, clover, daisy, dandelion ------------------------------
C = np.zeros((N, N, 8), np.float32); r = np.random.default_rng(70)
def cell(q, buf):
    im = buf.reshape(256, SS, 256, SS, 8); w = im[..., 5:6]; ws = w.sum((1, 3)); av = (im * w).sum((1, 3)) / np.maximum(ws, 1e-3); av[..., 5] = ws[..., 0] / SS ** 2; y, x = divmod(q, 2); C[y * 256:(y + 1) * 256, x * 256:(x + 1) * 256] = av
def fresh(): b = np.zeros((M, M, 8), np.float32); b[..., 7] = 1; return b
buf = fresh(); leaf(buf, 'apple', M * .5, M * .93, -np.pi / 2, M * .85, 1, np.array([.21, .105, .035]), r); cell(0, buf)
buf = fresh()
for k in range(3): leaf(buf, 'clover', M * .5, M * .5, -np.pi / 2 + k * 2.094, M * .40, .9 + .05 * k, np.array([.06, .15, .035]), r)
cell(1, buf); buf = fresh()
for k in range(26): leaf(buf, 'privet', M * .5, M * .5, k * 2 * np.pi / 26 + r.uniform(-.05, .05), M * r.uniform(.40, .47), .92 + .08 * (k % 2), np.array([.72, .70, .68]), r)
d = np.hypot(np.mgrid[0:M, 0:M][1] - M / 2, np.mgrid[0:M, 0:M][0] - M / 2) / M; m = d < .135; buf[m, 0:3] = np.array([.72, .42, .02]) * (1 - .5 * (d[m] / .135) ** 4)[:, None] * r.uniform(.75, 1.1, m.sum())[:, None]; buf[m, 5] = 1; cell(2, buf); buf = fresh()
for ring in range(4):
    for k in range(34): leaf(buf, 'privet', M * .5, M * .5, k * 2 * np.pi / 34 + ring * .09 + r.uniform(-.06, .06), M * (.47 - .1 * ring) * r.uniform(.9, 1), .7 + .1 * ring, np.array([.78, .50, .015]), r)
cell(3, buf); a = C[..., 5]; k = (a > .02)[..., None]
add('litter', srgb(np.where(k, C[..., :3], np.array([.2, .18, .08]))), np.clip(C[..., 3:5], -.9, .9), .8, a, np.clip(C[..., 7], .3, 1), C[..., 6])

def u8(a): return (np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)
S = lambda f: np.concatenate([f(l) for l in layers], 0)
Image.fromarray(u8(S(lambda l: l[1]))).save(f'{out}/col.jpg', quality=88, subsampling=0)
Image.fromarray(u8(S(lambda l: np.dstack([l[2] * .5 + .5, l[3]])))).save(f'{out}/nrm.jpg', quality=86, subsampling=0)
Image.fromarray(u8(S(lambda l: np.dstack([l[4], l[5], l[6]])))).save(f'{out}/ext.jpg', quality=84, subsampling=0)
print(len(layers), [l[0] for l in layers])
for l in layers: print(f'{l[0]:8} mean linear', lin(np.clip(l[1], 0, 1)).reshape(-1, 3).mean(0).round(3))
