# cordillera

A mountain range in your terminal, a different one for each word. The same word always draws the same mountains, in any of the six languages it is written in.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="examples/night.svg">
  <img src="examples/dusk.svg" alt="Snowy mountains in big pixels, with the lights of a city in the valley: the ones that the word santiago draws">
</picture>

```sh
cordillera santiago
cordillera santiago --time night
cordillera "your name" --svg > mountains.svg
```

## Install

With [Rust](https://rustup.rs):

```sh
cargo install --git https://github.com/VicentePareja/cordillera
```

## Six languages

The one in Rust came first. The others are the same program again, each in one file and only with the standard library of its language. All of them take the same options and draw the same mountains, byte by byte.

| Language | Run it from this folder |
|---|---|
| [Rust](src/lib.rs) | `cargo run --release -- santiago` |
| [C](c/cordillera.c) | `cc -O2 -std=c11 -ffp-contract=off -o cordillera c/cordillera.c -lm && ./cordillera santiago` |
| [Go](go/cordillera.go) | `go run go/cordillera.go santiago` |
| [Lua](lua/cordillera.lua) 5.4 | `lua lua/cordillera.lua santiago` |
| [Python](python/cordillera.py) | `python3 python/cordillera.py santiago` |
| [TypeScript](typescript/cordillera.ts) | `node typescript/cordillera.ts santiago` (Node 24, without compiling) |

Two languages can disagree on the last digit of `sin`, `exp` or `pow`. So the drawing only adds, subtracts, multiplies, divides and takes square roots, which IEEE 754 rounds the same everywhere, and the rest is made out of that. [`tests/same.py`](tests/same.py) runs the six with the same words, hours, sizes and mistakes, and compares what comes out, on x86 and on ARM.

## Options

| Option | Default | What it does |
|---|---|---|
| `-t`, `--time` | `dusk` | The light: `dawn`, `day`, `dusk` or `night` |
| `-w`, `--width` | `80` | Columns, from 20 to 400 |
| `-l`, `--lines` | `24` | Lines, from 8 to 200 |
| `--color` | | Colours even when it is not a terminal |
| `--plain` | | Only text, without colours |
| `--svg` | | A picture, to save in a file |

Capitals do not matter, from A to Z and from À to Þ. Without words, it makes some mountains up. It needs a terminal with 24-bit colour; in a pipe, or with `NO_COLOR` set, it draws with plain text.

## How it works

The word becomes a number (FNV-1a), and everything grows from it. Four ranges, one in front of the other, are ridged noise: big ridges with smaller ones on top. To shade a point, it looks at the slope of the ridge its spur comes down from, and asks whether that side faces the sun. Snow sticks above a wandering line, and the farther a range is, the more air there is in front of it. Each character is two pixels, `▀`, with a colour for each half.

No dependencies.

## Licence

MIT
