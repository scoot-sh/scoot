#!/usr/bin/env python3
"""mac-symbols.py [--write]: does scoot still build for macOS? No CI job runs on a Mac, but the
compiler makes macOS code anywhere, all but the last step: only Apple's linker says that a
function is not there. So the functions that the code asks of the system are held against
mac-symbols.txt, those with which it was linked on a Mac.

  --write   on a Mac: links the program, starts it, and writes the list

Exit 1 names what is not in the list: something of Linux that is not behind
`std.os.target() is .Linux`, or something new of macOS, which --write takes in.
Needs blood on PATH and its packages (`blood pkg fetch`)."""

import glob
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.realpath(__file__))
LIST = os.path.join(HERE, "mac-symbols.txt")
NAME = r'@("[^"]+"|[\w$.]+)'
HAS = re.compile(rf"^(?:define [^@\n]*{NAME}|{NAME} = (?!external))", re.M)
ASKS = re.compile(rf"^(?:declare [^@\n]*{NAME}|{NAME} = external)", re.M)


def build(folder, *how):
    command = ["blood", "build", "scoot.main", "--release", *how, "-o", folder]
    if subprocess.run(command, cwd=os.path.dirname(HERE), stdout=sys.stderr).returncode:
        sys.exit("mac-symbols: it does not build")


def asked(folder):
    has, asks = set(), set()
    for path in glob.glob(f"{folder}/*.ll"):
        with open(path, encoding="utf-8", errors="replace") as file:
            text = file.read()
        has |= {a or b for a, b in HAS.findall(text)}
        asks |= {a or b for a, b in ASKS.findall(text)}
    # The compiler's own words, and the mark by which it calls a name just as it stands.
    names = {n.strip('"').removeprefix("\\01") for n in asks - has if not n.startswith("llvm.")}
    if len(names) < 50:
        sys.exit(f"mac-symbols: only {len(names)} functions found: this proves nothing")
    return names


def main():
    write = sys.argv[1:] == ["--write"]
    if sys.argv[1:] and not write:
        sys.exit(__doc__)
    with tempfile.TemporaryDirectory() as folder:
        build(f"{folder}/ir", "--emit", "ir", "--target", "aarch64-macos")
        names = asked(f"{folder}/ir")
        if write:
            if sys.platform != "darwin":
                sys.exit("mac-symbols: --write needs a Mac, whose linker knows what is there")
            build(f"{folder}/scoot")
            subprocess.run([f"{folder}/scoot", "--version"], check=True)
            with open(LIST, "w", encoding="utf-8") as file:
                file.write("".join(f"{n}\n" for n in sorted(names)))
    with open(LIST, encoding="utf-8") as file:
        known = set(file.read().split())
    new = sorted(names - known)
    for name in new:
        print(f"{name}: not known to be on macOS")
    print(f"scoot asks {len(names)} functions of macOS, {len(new)} of them new")
    sys.exit(1 if new else 0)


main()
