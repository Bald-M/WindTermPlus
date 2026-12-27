#!/usr/bin/env python3
"""Cross-check the .term regex named groups against SuperTerm methods.

usage: python3 tools/term_groups.py [termfile]
"""
import re
import sys

import jsonish
from project_paths import DECOMPILED

DEFAULT_TERM = '/Applications/WindTerm.app/Contents/MacOS/terminal/terms/xterm-256color.term'
CLASSES = ('SuperTerm', 'SuperCommander')
def hdr(cls):
    return re.compile(r'/\* ={5,} ' + cls + r'::(.+?) ={5,} \*/')


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_TERM
    data = jsonish.load(path)
    print('term keys:', sorted(data.keys()))
    match = data.get('input', {}).get('match')
    if match is None:
        print('no input.match')
        return
    if isinstance(match, list):
        match = ''.join(match)
    print(f'input.match length: {len(match)} chars')
    groups = re.findall(r'\(\?[Pp]?<([A-Za-z0-9_]+)>', match)
    uniq = sorted(set(groups))
    print(f'named groups: {len(groups)} occurrences, {len(uniq)} unique')

    methods = {c: set() for c in CLASSES}
    for cls in CLASSES:
        path = DECOMPILED / (cls + '.c')
        for name in hdr(cls).findall(open(path, errors='replace').read()):
            m = name.split('(')[0]
            if not m.startswith('~'):
                methods[cls].add(m[:1].lower() + m[1:])
    low = {g: g[:1].lower() + g[1:] for g in uniq}
    hit = {g for g in uniq if any(low[g] in ms for ms in methods.values())}
    miss = [g for g in uniq if g not in hit]
    print(f'named groups resolved to a method: {len(hit)}/{len(uniq)}  unresolved: {len(miss)}')
    for cls in CLASSES:
        n = len({g for g in uniq if low[g] in methods[cls]})
        print(f'  {cls}: {n}')
    print('unresolved (parameter / inline groups):', ', '.join(miss))


if __name__ == '__main__':
    main()
