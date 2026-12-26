#!/usr/bin/env python3
"""options.py [TREE]: each option that a table of site/ names is there in the NixOS or home-manager
modules, and its usual value is the one the table gives: alone, with the desktop profile where the
table says so, and the same with the programs in Blood (programs.scoot.blood.enable). Needs nix."""
import json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
import read

HERE = os.path.dirname(os.path.realpath(__file__)); TREE = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else HERE + '/../../..')
ODD = [(r'package', 'which package it is, is said in words'), (r'lock\.command$|greeter\.look$', 'said in words'), (r'displays\.enable$', 'home-manager sets it, whose values are not read here'), (r'reload\.argv$', 'the whole of reload is null')]
# What the page has wrong (RUST-BUGS.md): it reads as desktop.audio.osd.dumpPackage.
WRONG = {'desktop.audio.osd.dumpPackage': 'desktop.audio.dumpPackage'}


def like(a): return re.sub(r'\s+', '', a or '').strip('"')


def main():
    got = subprocess.run(['nix', 'eval', '--json', '--impure', '--expr', f'import {HERE}/options.nix {{ tree = "{TREE}"; }}'], capture_output=True, text=True)
    if got.returncode: sys.exit('WRONG  nix cannot read the modules: ' + got.stderr[-1500:])
    sides = json.loads(got.stdout); held, idle, wrong = 0, [], 0
    for s in read.pages():
        head = next((k for k in ('Option', 'Piece / Option') if k in s.cells), None)
        if s.kind != 'row' or not head or s.page in ('reference/look-targets.md', 'scootlock/index.md'): continue
        # "`a.b.sunrise` / `.sunset`" with the usual values in the same order.
        whole, said = '', next((v for k, v in s.cells.items() if 'efault' in k), ''); values = read.codes(said); asked = [c for c in read.codes(s.cells[head]) if re.fullmatch(r'\.?[\w<>-]+(\.[\w<>-]+)*', c)]
        for i, name in enumerate(asked):
            whole = name if not name.startswith('.') else whole.rsplit('.', name.count('.'))[0] + name; bare = WRONG.get(whole, whole).replace('<name>', '*'); usual = values[i] if len(values) == len(asked) else values[0] if values else None; bad = []
            for which, side in zip(('Rust', 'Blood'), sides):
                its = [o for o in side if re.fullmatch(r'(programs\.(scoot\.|scootbar\.)?)?' + re.escape(bare).replace(r'\*', r'[^.]+'), o['name'].replace('<name>', '*'))]
                if not its: bad.append(f'{which}: there is no such option'); continue
                if any(re.search(p, name) for p, _ in ODD) or usual is None or not re.fullmatch(r'null|true|false|-?[\d.]+|".*"|\{ *\}|\[ *\]', usual): idle.append(name); continue
                if 'with the' in said and usual == 'true':
                    now = [o['now'] for o in its if o['now'] is not None]
                    if 'policy' not in said and now != [True]: bad.append(f'{which}: with the profile it is {now}')
                elif not any(like(o['default']) == like(usual) for o in its): bad.append(f'{which}: it is {[o["default"] for o in its]}')
            held += not bad; wrong += bool(bad)
            for b in bad: print(f'WRONG  {s.page}:{s.line} {whole} = {usual}: {b}')
    print(f'{held + wrong} options in the tables; {held} hold, {wrong} do not; of {len(set(idle))} only that they are there'); sys.exit(1 if wrong or held < 100 else 0)


main()
