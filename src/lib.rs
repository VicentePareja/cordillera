//! A mountain range for each word: the same word always draws the same mountains.
//!
//! The same program is in five more languages, and all of them draw the same, byte by byte.
//! For that, the arithmetic is only + - * / and sqrt, which IEEE 754 rounds the same everywhere:
//! sin, exp or pow change their last digit from one language to another.

use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// From this colour (0.0) to another one (1.0).
    fn mix(self, to: Rgb, t: f64) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t + 0.5).floor() as u8;
        Rgb(f(self.0, to.0), f(self.1, to.1), f(self.2, to.2))
    }

    fn light(self) -> f64 {
        (0.299 * self.0 as f64 + 0.587 * self.1 as f64 + 0.114 * self.2 as f64) / 255.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hour {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Hour {
    pub fn parse(name: &str) -> Option<Hour> {
        match name {
            "dawn" => Some(Hour::Dawn),
            "day" => Some(Hour::Day),
            "dusk" => Some(Hour::Dusk),
            "night" => Some(Hour::Night),
            _ => None,
        }
    }

    fn palette(self) -> Palette {
        let c = |hex: u32| Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        let (sky, sun, rock, snow, haze) = match self {
            Hour::Dawn => ([0x35426e, 0x9a7fa8, 0xf6c9a8], 0xfff0c9, 0x5d5a78, 0xffe3dc, 0xe3b3ab),
            Hour::Day => ([0x2f7fd0, 0x7db8ea, 0xd9eefb], 0xfffbe6, 0x6f6a68, 0xffffff, 0xb9d3e6),
            Hour::Dusk => ([0x2a1f4e, 0xb0476b, 0xffa552], 0xffe08a, 0x4d3554, 0xffb59e, 0xd9705f),
            Hour::Night => ([0x05070f, 0x0d1530, 0x1f2d52], 0xf1f3e4, 0x141a30, 0x8fa3cf, 0x26345c),
        };
        Palette { sky: sky.map(c), sun: c(sun), rock: c(rock), snow: c(snow), haze: c(haze) }
    }
}

struct Palette {
    sky: [Rgb; 3],
    sun: Rgb,
    rock: Rgb,
    snow: Rgb,
    haze: Rgb,
}

/// FNV-1a: turns a word into the number its mountains grow from. Capitals are the same as small
/// letters, from A to Z and from À to Þ (in UTF-8, 0xC3 and then from 0x80 to 0x9E, except ×).
pub fn seed(word: &str) -> u64 {
    let (mut hash, mut before) = (0xcbf2_9ce4_8422_2325_u64, 0);
    for b in word.bytes() {
        let capital = b.is_ascii_uppercase() || (before == 0xc3 && (0x80..=0x9e).contains(&b) && b != 0x97);
        hash = (hash ^ if capital { b + 32 } else { b } as u64).wrapping_mul(0x0100_0000_01b3);
        before = b;
    }
    hash
}

/// SplitMix64 over a seed and a position, as a number from 0.0 to 1.0.
fn chance(seed: u64, at: i64) -> f64 {
    let mut z = seed.wrapping_add((at as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

/// e to the minus x: four terms of its series for a small piece of x, multiplied by itself 1024 times.
fn fade(x: f64) -> f64 {
    let s = x / -1024.0;
    let mut e = 1.0 + s * (1.0 + s / 2.0 * (1.0 + s / 3.0 * (1.0 + s / 4.0)));
    for _ in 0..10 {
        e *= e;
    }
    e
}

/// Smooth noise along a line.
fn noise(seed: u64, x: f64) -> f64 {
    let (i, f) = (x.floor(), x - x.floor());
    let (a, b) = (chance(seed, i as i64), chance(seed, i as i64 + 1));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

/// The profile of a range: sharp ridges, with smaller ones on top of them.
fn ridge(seed: u64, x: f64) -> f64 {
    let (mut sum, mut size, mut total, mut step) = (0.0, 1.0, 0.0, 1.0);
    for octave in 0..6 {
        let n = noise(seed.wrapping_add(octave * 7919), x * step);
        sum += (1.0 - (2.0 * n - 1.0).abs()) * size;
        total += size;
        size *= 0.5;
        step *= 2.1;
    }
    sum / total
}

/// One range, from the farthest to the nearest.
struct Range {
    base: f64,  // how high its foot is, from 0.0 (bottom) to 1.0
    rise: f64,  // how much it climbs from there
    peaks: f64, // how many ridges fit across
    haze: f64,  // how much air there is in front of it
    snow: f64,  // from which height there is snow (more than 1.0: never)
}

const RANGES: [Range; 4] = [
    Range { base: 0.40, rise: 0.30, peaks: 6.0, haze: 0.72, snow: 0.60 },
    Range { base: 0.30, rise: 0.56, peaks: 4.0, haze: 0.30, snow: 0.56 },
    Range { base: 0.18, rise: 0.26, peaks: 5.0, haze: 0.22, snow: 2.0 },
    Range { base: 0.05, rise: 0.17, peaks: 3.0, haze: 0.0, snow: 2.0 },
];

pub struct Scene {
    pub width: usize,
    pub height: usize,
    pixels: Vec<Rgb>,
}

impl Scene {
    /// The mountains of a seed, `width` by `height` pixels.
    pub fn new(seed: u64, width: usize, height: usize, hour: Hour) -> Scene {
        let p = hour.palette();
        let (w, h) = (width as f64, height as f64);
        let mut scene = Scene { width, height, pixels: Vec::with_capacity(width * height) };

        // The sky, with its sun (or its moon, and the stars).
        let night = hour == Hour::Night;
        let sun_x = w * (0.18 + 0.64 * chance(seed, -1));
        let sun_y = h * if hour == Hour::Day || night { 0.16 } else { 0.36 };
        let size = h * if hour == Hour::Dusk { 0.085 } else { 0.06 };
        for y in 0..height {
            let f = y as f64 / (h * 0.72);
            let sky = if f < 0.5 { p.sky[0].mix(p.sky[1], f * 2.0) } else { p.sky[1].mix(p.sky[2], f * 2.0 - 1.0) };
            for x in 0..width {
                let (dx, dy) = (x as f64 + 0.5 - sun_x, y as f64 + 0.5 - sun_y);
                let far = (dx * dx + dy * dy).sqrt();
                let star = night && chance(seed ^ 0x57a5, (y * width + x) as i64) > 0.985;
                scene.pixels.push(if far < size {
                    p.sun
                } else if star {
                    sky.mix(p.snow, 0.35 + 0.65 * chance(seed, (y * width + x) as i64))
                } else {
                    sky.mix(p.sun, 0.42 * fade((far - size) / (h * 0.16)))
                });
            }
        }

        // The ranges, the nearest one last.
        for (i, range) in RANGES.iter().enumerate() {
            let own = seed.wrapping_add(1 + i as u64 * 104_729);
            let top = |x: f64| {
                let r = ridge(own, x / w * range.peaks + 10.0);
                range.base + range.rise * (r * r.sqrt().sqrt()) // r to the power of 1.25
            };
            let rock = p.rock.mix(Rgb(0, 0, 0), 0.2 * i as f64).mix(p.haze, range.haze);
            for x in 0..width {
                let peak = top(x as f64);
                for y in 0..height {
                    let up = 1.0 - (y as f64 + 0.5) / h;
                    if up > peak {
                        continue;
                    }
                    // Each spur runs down from the ridge, so its slope up there tells which side of it this is.
                    let down = (peak - up) * h;
                    let wander = 2.5 * noise(own ^ 0xfa11, y as f64 / 3.0);
                    let lean = x as f64 + down * 0.45 * if sun_x > x as f64 { -1.0 } else { 1.0 } + wander;
                    let slope = (top(lean + 1.5) - top(lean - 1.5)) * h * if sun_x > lean { -1.0 } else { 1.0 };
                    let lit = (0.5 + slope * 0.28).clamp(0.0, 1.0);
                    let snowline = range.snow + 0.10 * (noise(own ^ 0x5000, lean / 2.5) - 0.5) + 0.05 * (1.0 - lit);
                    let ground = if up > snowline { p.snow.mix(p.haze, range.haze * 0.6) } else { rock };
                    let color = ground.mix(Rgb(8, 8, 24), 0.38 * (1.0 - lit)).mix(p.sun, 0.12 * lit);
                    let mist = 0.35 * (1.0 - (up - range.base) / range.rise).clamp(0.0, 1.0) * range.haze.sqrt();
                    scene.pixels[y * width + x] = color.mix(p.haze, mist);
                }
            }
        }

        // The city in the valley: its lights, when there is little sun.
        if hour != Hour::Day {
            let from = height - (height / 9).max(1);
            for y in from..height {
                for x in 0..width {
                    let at = (y * width + x) as i64;
                    if chance(seed ^ 0xc17f, at) > 0.86 {
                        let warm = Rgb(255, 214, 130).mix(Rgb(255, 250, 230), chance(seed ^ 0xb1b, at));
                        let on = if night { 0.95 } else { 0.6 };
                        let under = scene.pixels[y * width + x];
                        scene.pixels[y * width + x] = under.mix(warm, on);
                    }
                }
            }
        }
        scene
    }

    pub fn at(&self, x: usize, y: usize) -> Rgb {
        self.pixels[y * self.width + x]
    }

    /// For a terminal with colours: each character is two pixels, one over the other.
    pub fn ansi(&self) -> String {
        let mut out = String::new();
        for y in (0..self.height).step_by(2) {
            let mut last = None;
            for x in 0..self.width {
                let (a, b) = (self.at(x, y), self.at(x, (y + 1).min(self.height - 1)));
                if last != Some((a, b)) {
                    let _ = write!(out, "\x1b[38;2;{};{};{};48;2;{};{};{}m", a.0, a.1, a.2, b.0, b.1, b.2);
                    last = Some((a, b));
                }
                out.push('▀');
            }
            out.push_str("\x1b[0m\n");
        }
        out
    }

    /// Without colours: the lighter, the denser.
    pub fn plain(&self) -> String {
        const INK: &[u8] = b" .:-=+*#%@";
        let mut out = String::new();
        for y in (0..self.height).step_by(2) {
            let row: String =
                (0..self.width).map(|x| INK[((self.at(x, y).light() * INK.len() as f64) as usize).min(INK.len() - 1)] as char).collect();
            out.push_str(row.trim_end());
            out.push('\n');
        }
        out
    }

    /// As a picture, with `scale` for each pixel. Pixels of the same colour in a row go together.
    pub fn svg(&self, scale: usize) -> String {
        let (w, h) = (self.width * scale, self.height * scale);
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {} {}\" shape-rendering=\"crispEdges\">\n",
            self.width, self.height
        );
        for y in 0..self.height {
            let mut x = 0;
            while x < self.width {
                let c = self.at(x, y);
                let run = (x..self.width).take_while(|&k| self.at(k, y) == c).count();
                let _ = writeln!(out, "<path fill=\"#{:02x}{:02x}{:02x}\" d=\"M{x} {y}h{run}v1h-{run}z\"/>", c.0, c.1, c.2);
                x += run;
            }
        }
        out.push_str("</svg>\n");
        out
    }
}
