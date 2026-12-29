# cordillera

A mountain range in your terminal, a different one for each word. The same word always draws the same mountains.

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

## Options

| Option | Default | What it does |
|---|---|---|
| `-t`, `--time` | `dusk` | The light: `dawn`, `day`, `dusk` or `night` |
| `-w`, `--width` | `80` | Columns, from 20 to 400 |
| `-l`, `--lines` | `24` | Lines, from 8 to 200 |
| `--color` | | Colours even when it is not a terminal |
| `--plain` | | Only text, without colours |
| `--svg` | | A picture, to save in a file |

Without words, it makes some mountains up. It needs a terminal with 24-bit colour; in a pipe, or with `NO_COLOR` set, it draws with plain text.

## How it works

The word becomes a number (FNV-1a), and everything grows from it. Four ranges, one in front of the other, are ridged noise: big ridges with smaller ones on top. To shade a point, it looks at the slope of the ridge its spur comes down from, and asks whether that side faces the sun. Snow sticks above a wandering line, and the farther a range is, the more air there is in front of it. Each character is two pixels, `▀`, with a colour for each half.

No dependencies: only the standard library.

## Licence

MIT
