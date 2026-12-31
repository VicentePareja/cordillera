#!/usr/bin/env python3
"""The six cordilleras draw the same, byte by byte, and say the same when something is wrong.

  python3 tests/same.py            all of them (it needs cargo, cc, go, lua 5.4 and node 24)
  python3 tests/same.py Go Lua     only some of them, against the one in Rust
"""

import os
import pty
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILT = ROOT / "target" / "ports"
RUST = [ROOT / "target" / "release" / "cordillera"]

BUILDS = {
    "Rust": ["cargo", "build", "--release", "--locked", "--quiet"],
    "C": ["cc", "-O2", "-std=c11", "-ffp-contract=off", "-Wall", "-Wextra", "-Werror", "-pedantic", "-o", BUILT / "c", "c/cordillera.c", "-lm"],
    "Go": ["go", "build", "-o", BUILT / "go", "go/cordillera.go"],
}
PORTS = {
    "C": [BUILT / "c"],
    "Go": [BUILT / "go"],
    "Lua": [shutil.which("lua5.4") or "lua", "lua/cordillera.lua"],
    "Python": [sys.executable, "python/cordillera.py"],
    "TypeScript": ["node", "typescript/cordillera.ts"],
}

HOURS = ["dawn", "day", "dusk", "night"]
WORDS = ["santiago", "Aconcagua", "los andes", "ñuñoa", "ÑUÑOA", "ÁRBOL × Þ ß", "Анды", "🏔", "", "-", "x" * 300]
CASES = [[word, "--time", hour, "--svg"] for word in WORDS for hour in HOURS]
CASES += [["valle", "-t", hour, "-w", str(w), "-l", str(l), out] for hour in HOURS for w, l in [(20, 8), (400, 8), (20, 200), (133, 41)] for out in ["--color", "--plain"]]
CASES += [["cerro", "-w", "400", "-l", "200", "--svg", "-t", hour] for hour in ["dusk", "night"]]
CASES += [["los", "-t", "night", "andes"], ["tres", "palabras", "juntas"], ["x", "--svg", "--plain"], ["x", "-w", "+90"], ["x", "-w", "090"]]
CASES += [["-h"], ["--help"], ["x", "-V"], ["--version"], ["--what"], ["-tnight"], ["-ñ"], ["--what", "--help"], ["--help", "--what"]]
CASES += [["-t"], ["-t", "noon"], ["-t", ""], ["-t", "toString"], ["-w"], ["-l"]]
CASES += [["-w", bad] for bad in ["19", "401", "-50", "8e1", "0x50", " 80", "80 ", "8_0", "", "+", "++80", "9" * 30, "٨٠"]]
CASES += [["-l", bad] for bad in ["7", "201", "x"]]


def run(command, args):
    done = subprocess.run([*command, *args], capture_output=True, cwd=ROOT, timeout=120)
    return done.returncode, done.stdout, done.stderr


def in_terminal(command, args, **env):
    """What it writes when its output is a terminal."""
    ours, its = pty.openpty()
    child = subprocess.Popen([*command, *args], stdout=its, cwd=ROOT, env={k: v for k, v in os.environ.items() if k != "NO_COLOR"} | env)
    os.close(its)
    out = b""
    try:
        while some := os.read(ours, 65536):
            out += some
    except OSError:  # Linux says it this way when the other side closes.
        pass
    os.close(ours)
    assert child.wait() == 0
    return out.replace(b"\r\n", b"\n")


def main():
    names = sys.argv[1:] or list(PORTS)
    BUILT.mkdir(parents=True, exist_ok=True)
    for name in ["Rust", *names]:
        if name in BUILDS:
            subprocess.run(BUILDS[name], check=True, cwd=ROOT)

    wrong = []

    def check(name, what, got, expected):
        if got != expected:
            wrong.append(f"{name}: {what}")

    with ThreadPoolExecutor(min(os.cpu_count() or 1, 4)) as pool:
        expected = list(pool.map(lambda case: run(RUST, case), CASES))
        for hour in ["dusk", "night"]:
            drawn = run(RUST, ["santiago", "--time", hour, "--width", "120", "--lines", "26", "--svg"])[1]
            check("Rust", f"examples/{hour}.svg", (ROOT / "examples" / f"{hour}.svg").read_bytes(), drawn)

        def compare(job):
            name, case, right = job
            check(name, " ".join(case)[:60] or "(nothing)", run(PORTS[name], case), right)

        list(pool.map(compare, [(name, case, right) for case, right in zip(CASES, expected) for name in names]))

        for name, command in [("Rust", RUST), *((n, PORTS[n]) for n in names)]:
            check(name, "colours in a terminal", in_terminal(command, ["andes"]), run(RUST, ["andes", "--color"])[1])
            check(name, "NO_COLOR in a terminal", in_terminal(command, ["andes"], NO_COLOR="1"), run(RUST, ["andes"])[1])
            check(name, "always the same without words", run(command, [])[1] == run(command, [])[1], False)
            closed = subprocess.run(["sh", "-c", '"$@" | head -n 1', "sh", *command, "andes", "--svg", "-w", "400", "-l", "50"], capture_output=True, cwd=ROOT)
            check(name, "a closed pipe", closed.stderr, b"")

    print("\n".join(wrong) or f"{len(CASES)} cases, and the same in Rust, {', '.join(names)}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
