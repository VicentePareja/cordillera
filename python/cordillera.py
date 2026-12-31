#!/usr/bin/env python3
"""cordillera in Python: a mountain range for each word, the same one that src/lib.rs draws.

  python3 python/cordillera.py santiago
"""

import os
import re
import sys
import time
from math import floor, sqrt

VERSION = "0.2.0"

HELP = """\
cordillera: a mountain range in your terminal, a different one for each word

Usage: cordillera [words] [options]

  The same words always draw the same mountains. Without any, it makes some up.

Options:
  -t, --time <dawn|day|dusk|night>  the light (dusk)
  -w, --width <columns>             from 20 to 400 (80)
  -l, --lines <lines>               from 8 to 200 (24)
      --color                       colours even when it is not a terminal
      --plain                       only text, without colours
      --svg                         a picture, to save in a file
  -h, --help                        this
  -V, --version                     the version
"""

U64 = (1 << 64) - 1

# The sky (from the top, three), the sun, the rock, the snow and the air.
PALETTES = {
    name: [tuple(bytes.fromhex(color)) for color in colors.split()]
    for name, colors in {
        "dawn": "35426e 9a7fa8 f6c9a8 fff0c9 5d5a78 ffe3dc e3b3ab",
        "day": "2f7fd0 7db8ea d9eefb fffbe6 6f6a68 ffffff b9d3e6",
        "dusk": "2a1f4e b0476b ffa552 ffe08a 4d3554 ffb59e d9705f",
        "night": "05070f 0d1530 1f2d52 f1f3e4 141a30 8fa3cf 26345c",
    }.items()
}

# How high its foot is, how much it climbs, how many ridges fit, the air in front of it, and where its snow starts.
RANGES = [
    (0.40, 0.30, 6.0, 0.72, 0.60),
    (0.30, 0.56, 4.0, 0.30, 0.56),
    (0.18, 0.26, 5.0, 0.22, 2.0),
    (0.05, 0.17, 3.0, 0.0, 2.0),
]


def unit(t):
    return 0.0 if t < 0.0 else 1.0 if t > 1.0 else t


def mix(a, b, t):
    """From one colour (0.0) to another one (1.0)."""
    t = unit(t)
    return tuple([floor(p + (q - p) * t + 0.5) for p, q in zip(a, b)])


def seed_of(word):
    """FNV-1a. Capitals are the same as small letters, from A to Z and from À to Þ."""
    value, before = 0xCBF29CE484222325, 0
    for b in word:
        capital = 0x41 <= b <= 0x5A or (before == 0xC3 and 0x80 <= b <= 0x9E and b != 0x97)
        value = (value ^ (b + 32 if capital else b)) * 0x100000001B3 & U64
        before = b
    return value


def chance(seed, at):
    """SplitMix64 over a seed and a position, as a number from 0.0 to 1.0."""
    z = (seed + at * 0x9E3779B97F4A7C15) & U64
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9 & U64
    z = (z ^ (z >> 27)) * 0x94D049BB133111EB & U64
    return ((z ^ (z >> 31)) >> 11) / (1 << 53)


def fade(x):
    """e to the minus x, only with sums and products."""
    s = x / -1024.0
    e = 1.0 + s * (1.0 + s / 2.0 * (1.0 + s / 3.0 * (1.0 + s / 4.0)))
    for _ in range(10):
        e *= e
    return e


class Chances(dict):
    """The chances of a seed: each one is worked out once, because the ridges ask for the same ones many times."""

    def __init__(self, seed):
        self.seed = seed

    def __missing__(self, at):
        self[at] = value = chance(self.seed, at)
        return value


def noise(chances, x):
    i = floor(x)
    f = x - i
    a, b = chances[i], chances[i + 1]
    return a + (b - a) * f * f * (3.0 - 2.0 * f)


def ridge(octaves, x):
    """The profile of a range: sharp ridges, with smaller ones on top of them."""
    total, size, sizes, step = 0.0, 1.0, 0.0, 1.0
    for chances in octaves:
        total += (1.0 - abs(2.0 * noise(chances, x * step) - 1.0)) * size
        sizes += size
        size *= 0.5
        step *= 2.1
    return total / sizes


def scene(seed, width, height, hour):
    *skies, sun, bare, white, air = PALETTES[hour]
    w, h = float(width), float(height)
    pixels = []

    # The sky, with its sun (or its moon, and the stars).
    night = hour == "night"
    sun_x = w * (0.18 + 0.64 * chance(seed, -1))
    sun_y = h * (0.16 if hour in ("day", "night") else 0.36)
    size = h * (0.085 if hour == "dusk" else 0.06)
    for y in range(height):
        f = y / (h * 0.72)
        sky = mix(skies[0], skies[1], f * 2.0) if f < 0.5 else mix(skies[1], skies[2], f * 2.0 - 1.0)
        for x in range(width):
            at = y * width + x
            dx, dy = x + 0.5 - sun_x, y + 0.5 - sun_y
            far = sqrt(dx * dx + dy * dy)
            if far < size:
                pixels.append(sun)
            elif night and chance(seed ^ 0x57A5, at) > 0.985:
                pixels.append(mix(sky, white, 0.35 + 0.65 * chance(seed, at)))
            else:
                pixels.append(mix(sky, sun, 0.42 * fade((far - size) / (h * 0.16))))

    # The ranges, the nearest one last.
    for i, (base, rise, peaks, haze, snow) in enumerate(RANGES):
        own = seed + 1 + i * 104729 & U64
        octaves = [Chances(own + octave * 7919 & U64) for octave in range(6)]
        wanders, edges = Chances(own ^ 0xFA11), Chances(own ^ 0x5000)

        def top(x):
            r = ridge(octaves, x / w * peaks + 10.0)
            return base + rise * (r * sqrt(sqrt(r)))

        rock = mix(mix(bare, (0, 0, 0), 0.2 * i), air, haze)
        for x in range(width):
            peak = top(x)
            for y in range(height):
                up = 1.0 - (y + 0.5) / h
                if up > peak:
                    continue
                # Each spur runs down from the ridge: the slope up there tells which side of it this is.
                down = (peak - up) * h
                lean = x + down * 0.45 * (-1.0 if sun_x > x else 1.0) + 2.5 * noise(wanders, y / 3.0)
                slope = (top(lean + 1.5) - top(lean - 1.5)) * h * (-1.0 if sun_x > lean else 1.0)
                lit = unit(0.5 + slope * 0.28)
                snowline = snow + 0.10 * (noise(edges, lean / 2.5) - 0.5) + 0.05 * (1.0 - lit)
                ground = mix(white, air, haze * 0.6) if up > snowline else rock
                color = mix(mix(ground, (8, 8, 24), 0.38 * (1.0 - lit)), sun, 0.12 * lit)
                mist = 0.35 * unit(1.0 - (up - base) / rise) * sqrt(haze)
                pixels[y * width + x] = mix(color, air, mist)

    # The city in the valley: its lights, when there is little sun.
    if hour != "day":
        for at in range((height - max(height // 9, 1)) * width, height * width):
            if chance(seed ^ 0xC17F, at) > 0.86:
                warm = mix((255, 214, 130), (255, 250, 230), chance(seed ^ 0xB1B, at))
                pixels[at] = mix(pixels[at], warm, 0.95 if night else 0.6)

    return [pixels[at : at + width] for at in range(0, width * height, width)]


def ansi(rows):
    """For a terminal with colours: each character is two pixels, one over the other."""
    out = []
    for above, below in zip(rows[::2], rows[1::2]):
        last = None
        for pair in zip(above, below):
            if pair != last:
                out.append("\x1b[38;2;%d;%d;%d;48;2;%d;%d;%dm" % (pair[0] + pair[1]))
                last = pair
            out.append("▀")
        out.append("\x1b[0m\n")
    return "".join(out)


def plain(rows):
    """Without colours: the lighter, the denser."""

    def ink(color):
        r, g, b = color
        return " .:-=+*#%@"[min(int((0.299 * r + 0.587 * g + 0.114 * b) / 255.0 * 10.0), 9)]

    return "".join("".join(map(ink, row)).rstrip() + "\n" for row in rows[::2])


def svg(rows):
    """As a picture. Pixels of the same colour in a row go together."""
    width, height = len(rows[0]), len(rows)
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width * 8}" height="{height * 8}" '
        f'viewBox="0 0 {width} {height}" shape-rendering="crispEdges">\n'
    ]
    for y, row in enumerate(rows):
        x = 0
        while x < width:
            run = 1
            while x + run < width and row[x + run] == row[x]:
                run += 1
            out.append('<path fill="#%02x%02x%02x" ' % row[x] + f'd="M{x} {y}h{run}v1h-{run}z"/>\n')
            x += run
    return "".join(out) + "</svg>\n"


class Wrong(Exception):
    pass


def number(name, text, low, high):
    if not re.fullmatch(r"\+?[0-9]{1,40}", text) or not low <= int(text) <= high:
        raise Wrong(f"{name} takes a number from {low} to {high}")
    return int(text)


def run(args):
    words, hour, width, lines, output = [], "dusk", 80, 24, None
    args = iter(args)
    for arg in args:
        if arg in ("-h", "--help"):
            return HELP
        elif arg in ("-V", "--version"):
            return f"cordillera {VERSION}\n"
        elif arg in ("-t", "--time"):
            hour = next(args, "")
            if hour not in PALETTES:
                raise Wrong("--time takes dawn, day, dusk or night")
        elif arg in ("-w", "--width"):
            width = number("--width", next(args, ""), 20, 400)
        elif arg in ("-l", "--lines"):
            lines = number("--lines", next(args, ""), 8, 200)
        elif arg in ("--color", "--plain", "--svg"):
            output = {"--color": ansi, "--plain": plain, "--svg": svg}[arg]
        elif arg.startswith("-") and arg != "-":
            raise Wrong(f"I do not know {arg}")
        else:
            words.append(arg)
    seed = seed_of(os.fsencode(" ".join(words))) if words else time.time_ns() & U64
    if output is None:
        output = ansi if "NO_COLOR" not in os.environ and sys.stdout.isatty() else plain
    return output(scene(seed, width, lines * 2, hour))


def main():
    try:
        text = run(sys.argv[1:])
    except Wrong as why:
        sys.stderr.buffer.write(os.fsencode(f"cordillera: {why}. Try --help\n"))
        return 2
    try:
        sys.stdout.buffer.write(text.encode())
        sys.stdout.flush()
    except BrokenPipeError:  # As with `| head`: it is not a mistake.
        os.dup2(os.open(os.devnull, os.O_WRONLY), sys.stdout.fileno())
    return 0


if __name__ == "__main__":
    sys.exit(main())
