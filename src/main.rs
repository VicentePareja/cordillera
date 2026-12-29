use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use cordillera::{seed, Hour, Scene};

const HELP: &str = "\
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
";

#[derive(Debug, PartialEq)]
enum Output {
    Auto,
    Color,
    Plain,
    Svg,
}

#[derive(Debug, PartialEq)]
struct Options {
    words: Vec<String>,
    hour: Hour,
    width: usize,
    lines: usize,
    output: Output,
}

#[derive(Debug, PartialEq)]
enum Command {
    Draw(Options),
    Say(String),
}

fn parse(args: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut o = Options { words: vec![], hour: Hour::Dusk, width: 80, lines: 24, output: Output::Auto };
    let mut args = args;
    let number = |name: &str, value: Option<String>, low: usize, high: usize| {
        value.and_then(|v| v.parse().ok()).filter(|n| (low..=high).contains(n)).ok_or(format!("{name} takes a number from {low} to {high}"))
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Say(HELP.into())),
            "-V" | "--version" => return Ok(Command::Say(format!("cordillera {}\n", env!("CARGO_PKG_VERSION")))),
            "-t" | "--time" => {
                let name = args.next().unwrap_or_default();
                o.hour = Hour::parse(&name).ok_or("--time takes dawn, day, dusk or night")?;
            }
            "-w" | "--width" => o.width = number("--width", args.next(), 20, 400)?,
            "-l" | "--lines" => o.lines = number("--lines", args.next(), 8, 200)?,
            "--color" => o.output = Output::Color,
            "--plain" => o.output = Output::Plain,
            "--svg" => o.output = Output::Svg,
            other if other.starts_with('-') && other.len() > 1 => return Err(format!("I do not know {other}")),
            _ => o.words.push(arg),
        }
    }
    Ok(Command::Draw(o))
}

fn draw(o: &Options) -> String {
    let number = if o.words.is_empty() {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
    } else {
        seed(&o.words.join(" "))
    };
    let scene = Scene::new(number, o.width, o.lines * 2, o.hour);
    let colors = std::env::var_os("NO_COLOR").is_none() && io::stdout().is_terminal();
    match o.output {
        Output::Svg => scene.svg(8),
        Output::Color => scene.ansi(),
        Output::Auto if colors => scene.ansi(),
        _ => scene.plain(),
    }
}

fn main() -> ExitCode {
    let text = match parse(std::env::args().skip(1)) {
        Ok(Command::Draw(o)) => draw(&o),
        Ok(Command::Say(text)) => text,
        Err(why) => {
            eprintln!("cordillera: {why}. Try --help");
            return ExitCode::from(2);
        }
    };
    // A closed pipe, as with `| head`, is not a mistake.
    let _ = io::stdout().write_all(text.as_bytes());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn reads_words_and_options_in_any_order() {
        let Ok(Command::Draw(o)) = run(&["los", "-t", "night", "andes", "--width", "100"]) else { panic!() };
        assert_eq!(o.words, ["los", "andes"]);
        assert_eq!((o.hour, o.width, o.lines), (Hour::Night, 100, 24));
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(run(&["--time", "noon"]).unwrap_err().contains("dawn, day, dusk or night"));
        assert!(run(&["--width", "5"]).unwrap_err().contains("20 to 400"));
        assert!(run(&["--lines"]).unwrap_err().contains("8 to 200"));
        assert!(run(&["--what"]).unwrap_err().contains("--what"));
    }
}
