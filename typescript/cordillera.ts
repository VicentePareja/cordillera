// cordillera in TypeScript: a mountain range for each word, the same one that src/lib.rs draws.
//
//   node typescript/cordillera.ts santiago
//
// Node runs it as it is, without compiling: its types can be erased.

const VERSION = "0.2.0";

const HELP = `\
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
`;

/** A colour, as 0xrrggbb. */
type Rgb = number;
type Hour = "dawn" | "day" | "dusk" | "night";
type Palette = { sky: [Rgb, Rgb, Rgb]; sun: Rgb; rock: Rgb; snow: Rgb; haze: Rgb };
type Scene = { width: number; height: number; pixels: Uint32Array };

const PALETTES: Record<Hour, Palette> = {
  dawn: { sky: [0x35426e, 0x9a7fa8, 0xf6c9a8], sun: 0xfff0c9, rock: 0x5d5a78, snow: 0xffe3dc, haze: 0xe3b3ab },
  day: { sky: [0x2f7fd0, 0x7db8ea, 0xd9eefb], sun: 0xfffbe6, rock: 0x6f6a68, snow: 0xffffff, haze: 0xb9d3e6 },
  dusk: { sky: [0x2a1f4e, 0xb0476b, 0xffa552], sun: 0xffe08a, rock: 0x4d3554, snow: 0xffb59e, haze: 0xd9705f },
  night: { sky: [0x05070f, 0x0d1530, 0x1f2d52], sun: 0xf1f3e4, rock: 0x141a30, snow: 0x8fa3cf, haze: 0x26345c },
};

/** From the farthest to the nearest: how high its foot is, how much it climbs, how many ridges fit, the air in front of it, and where its snow starts. */
const RANGES = [
  { base: 0.4, rise: 0.3, peaks: 6, haze: 0.72, snow: 0.6 },
  { base: 0.3, rise: 0.56, peaks: 4, haze: 0.3, snow: 0.56 },
  { base: 0.18, rise: 0.26, peaks: 5, haze: 0.22, snow: 2 },
  { base: 0.05, rise: 0.17, peaks: 3, haze: 0, snow: 2 },
];

const parts = (c: Rgb): [number, number, number] => [c >> 16, (c >> 8) & 255, c & 255];

const unit = (t: number) => Math.min(Math.max(t, 0), 1);

/** From one colour (0.0) to another one (1.0). */
function mix(a: Rgb, b: Rgb, t: number): Rgb {
  t = unit(t);
  const blend = (p: number, q: number) => Math.floor(p + (q - p) * t + 0.5);
  return (blend(a >> 16, b >> 16) << 16) | (blend((a >> 8) & 255, (b >> 8) & 255) << 8) | blend(a & 255, b & 255);
}

const u64 = (n: bigint) => BigInt.asUintN(64, n);

/** FNV-1a. Capitals are the same as small letters, from A to Z and from À to Þ. */
function seedOf(word: string): bigint {
  let hash = 0xcbf29ce484222325n;
  let before = 0;
  for (const b of new TextEncoder().encode(word)) {
    const capital = (b >= 0x41 && b <= 0x5a) || (before === 0xc3 && b >= 0x80 && b <= 0x9e && b !== 0x97);
    hash = u64((hash ^ BigInt(capital ? b + 32 : b)) * 0x100000001b3n);
    before = b;
  }
  return hash;
}

/** SplitMix64 over a seed and a position, as a number from 0.0 to 1.0. */
function chance(seed: bigint, at: number): number {
  let z = u64(seed + BigInt(at) * 0x9e3779b97f4a7c15n);
  z = u64((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n);
  z = u64((z ^ (z >> 27n)) * 0x94d049bb133111ebn);
  return Number((z ^ (z >> 31n)) >> 11n) / 2 ** 53;
}

/** e to the minus x, only with sums and products. */
function fade(x: number): number {
  const s = x / -1024;
  let e = 1 + s * (1 + (s / 2) * (1 + (s / 3) * (1 + s / 4)));
  for (let i = 0; i < 10; i++) e *= e;
  return e;
}

/** Smooth noise along a line. It remembers its chances: working one out is slow with a bigint. */
function noise(seed: bigint): (x: number) => number {
  const known = new Map<number, number>();
  const at = (i: number) => {
    let value = known.get(i);
    if (value === undefined) known.set(i, (value = chance(seed, i)));
    return value;
  };
  return (x) => {
    const i = Math.floor(x);
    const f = x - i;
    const a = at(i);
    return a + (at(i + 1) - a) * f * f * (3 - 2 * f);
  };
}

/** The profile of a range: sharp ridges, with smaller ones on top of them. */
function ridge(seed: bigint): (x: number) => number {
  const octaves = [0n, 1n, 2n, 3n, 4n, 5n].map((octave) => noise(seed + octave * 7919n));
  return (x) => {
    let [sum, size, total, step] = [0, 1, 0, 1];
    for (const octave of octaves) {
      sum += (1 - Math.abs(2 * octave(x * step) - 1)) * size;
      total += size;
      size *= 0.5;
      step *= 2.1;
    }
    return sum / total;
  };
}

function draw(seed: bigint, width: number, height: number, hour: Hour): Scene {
  const p = PALETTES[hour];
  const pixels = new Uint32Array(width * height);

  // The sky, with its sun (or its moon, and the stars).
  const night = hour === "night";
  const sunX = width * (0.18 + 0.64 * chance(seed, -1));
  const sunY = height * (hour === "day" || night ? 0.16 : 0.36);
  const size = height * (hour === "dusk" ? 0.085 : 0.06);
  for (let y = 0; y < height; y++) {
    const f = y / (height * 0.72);
    const sky = f < 0.5 ? mix(p.sky[0], p.sky[1], f * 2) : mix(p.sky[1], p.sky[2], f * 2 - 1);
    for (let x = 0; x < width; x++) {
      const at = y * width + x;
      const [dx, dy] = [x + 0.5 - sunX, y + 0.5 - sunY];
      const far = Math.sqrt(dx * dx + dy * dy);
      if (far < size) pixels[at] = p.sun;
      else if (night && chance(seed ^ 0x57a5n, at) > 0.985) pixels[at] = mix(sky, p.snow, 0.35 + 0.65 * chance(seed, at));
      else pixels[at] = mix(sky, p.sun, 0.42 * fade((far - size) / (height * 0.16)));
    }
  }

  // The ranges, the nearest one last.
  RANGES.forEach((range, i) => {
    const own = u64(seed + 1n + BigInt(i) * 104729n);
    const [profile, wander, edge] = [ridge(own), noise(own ^ 0xfa11n), noise(own ^ 0x5000n)];
    const top = (x: number) => {
      const r = profile((x / width) * range.peaks + 10);
      return range.base + range.rise * (r * Math.sqrt(Math.sqrt(r)));
    };
    const rock = mix(mix(p.rock, 0x000000, 0.2 * i), p.haze, range.haze);
    for (let x = 0; x < width; x++) {
      const peak = top(x);
      for (let y = 0; y < height; y++) {
        const up = 1 - (y + 0.5) / height;
        if (up > peak) continue;
        // Each spur runs down from the ridge: the slope up there tells which side of it this is.
        const down = (peak - up) * height;
        const lean = x + down * 0.45 * (sunX > x ? -1 : 1) + 2.5 * wander(y / 3);
        const slope = (top(lean + 1.5) - top(lean - 1.5)) * height * (sunX > lean ? -1 : 1);
        const lit = unit(0.5 + slope * 0.28);
        const snowline = range.snow + 0.1 * (edge(lean / 2.5) - 0.5) + 0.05 * (1 - lit);
        const ground = up > snowline ? mix(p.snow, p.haze, range.haze * 0.6) : rock;
        const color = mix(mix(ground, 0x080818, 0.38 * (1 - lit)), p.sun, 0.12 * lit);
        const mist = 0.35 * unit(1 - (up - range.base) / range.rise) * Math.sqrt(range.haze);
        pixels[y * width + x] = mix(color, p.haze, mist);
      }
    }
  });

  // The city in the valley: its lights, when there is little sun.
  if (hour !== "day") {
    const deep = Math.max(Math.floor(height / 9), 1);
    for (let at = (height - deep) * width; at < pixels.length; at++) {
      if (chance(seed ^ 0xc17fn, at) > 0.86) {
        const warm = mix(0xffd682, 0xfffae6, chance(seed ^ 0xb1bn, at));
        pixels[at] = mix(pixels[at]!, warm, night ? 0.95 : 0.6);
      }
    }
  }
  return { width, height, pixels };
}

/** For a terminal with colours: each character is two pixels, one over the other. */
function ansi({ width, height, pixels }: Scene): string {
  let out = "";
  for (let y = 0; y < height; y += 2) {
    let last = "";
    for (let at = y * width; at < (y + 1) * width; at++) {
      const color = `\x1b[38;2;${parts(pixels[at]!).join(";")};48;2;${parts(pixels[at + width]!).join(";")}m`;
      if (color !== last) out += last = color;
      out += "▀";
    }
    out += "\x1b[0m\n";
  }
  return out;
}

/** Without colours: the lighter, the denser. */
function plain({ width, height, pixels }: Scene): string {
  let out = "";
  for (let y = 0; y < height; y += 2) {
    let row = "";
    for (const c of pixels.subarray(y * width, (y + 1) * width)) {
      const [r, g, b] = parts(c);
      row += " .:-=+*#%@"[Math.min(Math.floor(((0.299 * r + 0.587 * g + 0.114 * b) / 255) * 10), 9)];
    }
    out += row.trimEnd() + "\n";
  }
  return out;
}

/** As a picture. Pixels of the same colour in a row go together. */
function svg({ width, height, pixels }: Scene): string {
  let out = `<svg xmlns="http://www.w3.org/2000/svg" width="${width * 8}" height="${height * 8}" viewBox="0 0 ${width} ${height}" shape-rendering="crispEdges">\n`;
  for (let y = 0; y < height; y++) {
    const row = pixels.subarray(y * width, (y + 1) * width);
    for (let x = 0, run = 1; x < width; x += run) {
      for (run = 1; x + run < width && row[x + run] === row[x]; ) run++;
      out += `<path fill="#${row[x]!.toString(16).padStart(6, "0")}" d="M${x} ${y}h${run}v1h-${run}z"/>\n`;
    }
  }
  return out + "</svg>\n";
}

class Wrong extends Error {}

function number(name: string, text: string | undefined, low: number, high: number): number {
  const n = /^\+?[0-9]+$/.test(text ?? "") ? Number(text) : NaN;
  if (!(n >= low && n <= high)) throw new Wrong(`${name} takes a number from ${low} to ${high}`);
  return n;
}

function run(args: string[]): string {
  const words: string[] = [];
  let hour: Hour = "dusk";
  let [width, lines] = [80, 24];
  let output: ((scene: Scene) => string) | undefined;
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    if (arg === "-h" || arg === "--help") return HELP;
    else if (arg === "-V" || arg === "--version") return `cordillera ${VERSION}\n`;
    else if (arg === "-t" || arg === "--time") {
      const name = args[++i] ?? "";
      if (!Object.hasOwn(PALETTES, name)) throw new Wrong("--time takes dawn, day, dusk or night");
      hour = name as Hour;
    } else if (arg === "-w" || arg === "--width") width = number("--width", args[++i], 20, 400);
    else if (arg === "-l" || arg === "--lines") lines = number("--lines", args[++i], 8, 200);
    else if (arg === "--color") output = ansi;
    else if (arg === "--plain") output = plain;
    else if (arg === "--svg") output = svg;
    else if (arg.startsWith("-") && arg !== "-") throw new Wrong(`I do not know ${arg}`);
    else words.push(arg);
  }
  const seed = words.length ? seedOf(words.join(" ")) : BigInt(Date.now()) * 1_000_000n + (process.hrtime.bigint() % 1_000_000n);
  output ??= process.env.NO_COLOR === undefined && process.stdout.isTTY ? ansi : plain;
  return output(draw(seed, width, lines * 2, hour));
}

// A closed pipe, as with `| head`, is not a mistake.
process.stdout.on("error", () => {});
try {
  process.stdout.write(run(process.argv.slice(2)));
} catch (why) {
  if (!(why instanceof Wrong)) throw why;
  process.stderr.write(`cordillera: ${why.message}. Try --help\n`);
  process.exitCode = 2;
}
