"""Makes assets/sound/*.ogg, assets/sound/CREDITS.md and src/clips.rs from the
original recordings.

    python3 -I crates/catsound/tools/mksound.py <folder with the originals> [report.json]

The originals are not in the repository. sources.json next to this script lists
where each one comes from, with author and licence as its own page states them.
cuts.txt says which part becomes which sound. Needs ffmpeg and numpy.
"""
import json, os, re, subprocess, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "../../../assets/sound")
RATE = 32000
# Loudness aimed for, per kind, in dB (loudest 200 ms, treble weighted).
LEVEL = {"Purr": -20, "Trill": -19, "Chatter": -22, "Hiss": -19, "Growl": -19, "DogGrowl": -19, "Rain": -24,
         "Wind": -24, "Waves": -22, "StepHard": -22, "StepGravel": -22, "StepGrass": -24}


def load(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-vn", "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).astype(np.float64)


def filt(x, lo, hi):
    """Cuts below lo and above hi with soft edges and no shift in time."""
    n = len(x) + RATE // 2
    X = np.fft.rfft(x, n)
    f = np.fft.rfftfreq(n, 1 / RATE)
    g = 1 / (1 + (lo / np.maximum(f, 1e-3)) ** 8) if lo else np.ones_like(f)
    if hi:
        g = g / (1 + (f / hi) ** 12)
    return np.fft.irfft(X * g, n)[:len(x)]


def denoise(x, noise, depth):
    """Turns down what is no louder than the background, measured in `noise`."""
    N, H = 1024, 256
    w = np.sqrt(np.hanning(N + 1)[:N])
    pad = lambda v: np.concatenate([np.zeros(N), v, np.zeros(N + H)])
    fr = lambda v: np.stack([v[i:i + N] * w for i in range(0, len(v) - N, H)])
    if len(noise) < 2 * N:
        noise = np.tile(noise, 2 * N // max(1, len(noise)) + 1)
    floor = np.sqrt((np.abs(np.fft.rfft(fr(noise), axis=1)) ** 2).mean(0))
    X = np.fft.rfft(fr(pad(x)), axis=1)
    snr = np.abs(X) ** 2 / (floor ** 2 * 4 + 1e-20)
    g = np.maximum(snr / (1 + snr), 10 ** (-depth / 20))
    # Smooth over time and pitch, so that no lonely chirps are left over.
    k = np.array([1, 2, 3, 2, 1]) / 9
    g = np.apply_along_axis(lambda v: np.convolve(v, k, "same"), 0, g)
    g = np.apply_along_axis(lambda v: np.convolve(v, [.25, .5, .25], "same"), 1, g)
    y = np.zeros(len(x) + 3 * N + H)
    for i, f in enumerate(np.fft.irfft(X * g, N, axis=1)):
        y[i * H:i * H + N] += f * w
    return y[N:N + len(x)] / 2


def loud(x):
    """Loudest 200 ms, with the bass turned down as the ear does."""
    y = filt(np.concatenate([x, np.zeros(1600)]), 120, None)
    n = min(len(y), RATE // 5)
    e = np.convolve(y ** 2, np.ones(n) / n, "valid")
    return 10 * np.log10(e.max() + 1e-12)


def main():
    raw = sys.argv[1]
    src = json.load(open(os.path.join(HERE, "sources.json")))
    os.makedirs(OUT, exist_ok=True)
    for f in os.listdir(OUT):
        if f.endswith(".ogg"):
            os.remove(os.path.join(OUT, f))
    rows, used, report = [], {}, []
    cache = {}
    for line in open(os.path.join(HERE, "cuts.txt")):
        line = line.split("#")[0].split()
        if not line:
            continue
        name, kind, shape, who, key, t0, t1 = line[:7]
        opt = dict(o.split("=") for o in line[7:])
        if key not in cache:
            cache = {key: load(os.path.join(raw, src[key]["file"]))}
        x = cache[key]
        a, b = int(float(t0) * RATE), int(float(t1) * RATE)
        y = x[max(0, a - RATE):b + RATE]
        off = a - max(0, a - RATE)
        lo, hi = float(opt.get("lo", 60)), float(opt.get("hi", 0))
        y = filt(y, lo, hi)
        if "nr" in opt:
            n0, n1 = (float(v) for v in opt["quiet"].split("-"))
            y = denoise(y, filt(x[int(n0 * RATE):int(n1 * RATE)], lo, hi), float(opt["nr"]))
        y = y[off:off + b - a]
        i, o = float(opt.get("in", 0.008)), float(opt.get("out", 0.04))
        if shape == "Loop":
            i = o = 0.005
        n = int(i * RATE); y[:n] *= np.sin(np.linspace(0, np.pi / 2, n)) ** 2
        n = int(o * RATE); y[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
        g = LEVEL.get(kind, -16) + float(opt.get("gain", 0)) - loud(y)
        g = min(g, 20 * np.log10(0.8 / np.abs(y).max()))
        y *= 10 ** (g / 20)
        f = os.path.join(OUT, name + ".ogg")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-map_metadata", "-1",
                        "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", opt.get("q", "3"), f],
                       input=y.astype(np.float32).tobytes(), check=True)
        rows.append((name, kind, shape, who))
        used.setdefault(key, []).append((name, t0, t1, "nr" in opt))
        report.append(dict(name=name, kind=kind, secs=len(y) / RATE, gain=g, loud=loud(y), peak=20 * np.log10(np.abs(y).max()), bytes=os.path.getsize(f)))
    whos = sorted({r[3] for r in rows})
    with open(os.path.join(HERE, "../src/clips.rs"), "w") as f:
        f.write("// Written by tools/mksound.py. Do not edit.\n\nuse crate::bank::{Entry, Kind::*, Shape::*};\n\n")
        f.write("macro_rules! e {\n    ($name:literal, $kind:expr, $shape:expr, $who:literal) => {\n        Entry {\n            name: $name,\n"
                "            kind: $kind,\n            shape: $shape,\n            who: $who,\n            #[cfg(feature = \"embed\")]\n"
                "            ogg: include_bytes!(concat!(\"../../../assets/sound/\", $name, \".ogg\")),\n        }\n    };\n}\n\n")
        f.write("#[rustfmt::skip]\npub static CLIPS: &[Entry] = &[\n")
        for n, k, s, w in rows:
            f.write(f'    e!("{n}", {k}, {s}, {whos.index(w)}),\n')
        f.write("];\n")
    text = open(os.path.join(HERE, "credits_head.md")).read()
    text += "\n| Sounds | Original | Author | Licence | Seconds used |\n| --- | --- | --- | --- | --- |\n"
    LINK = {"CC0": "https://creativecommons.org/publicdomain/zero/1.0/", "Public domain": None}
    for k, v in used.items():
        s = src[k]
        l = s["licence"]
        link = LINK.get(l, "https://creativecommons.org/licenses/by/" + l.split()[-1] + "/")
        l = f"[{l}]({link})" if link else l
        clean = ", noise reduced" if any(c[3] for c in v) else ""
        cell = lambda t: t.replace("|", "/")
        parts = ", ".join(f"{a}–{b}" for _, a, b, _ in v)
        f = ", ".join(f"`{n}`" for n, *_ in v)
        text += f"| {f} | [{cell(s['title'])}]({s['page']}) | {cell(s['author'])} | {l} | {parts}{clean} |\n"
    open(os.path.join(OUT, "CREDITS.md"), "w").write(text)
    total = sum(r["bytes"] for r in report)
    for r in report:
        print(f"{r['name']:14} {r['kind']:10} {r['secs']:6.2f} s  gain {r['gain']:+5.1f}  loud {r['loud']:6.1f}  peak {r['peak']:5.1f}  {r['bytes'] / 1000:6.1f} kB")
    print(f"{len(rows)} sounds, {total / 1e6:.2f} MB")


main()
