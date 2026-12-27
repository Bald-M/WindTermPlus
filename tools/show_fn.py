#!/usr/bin/env python3
"""Print one decompiled function (or list matches) from workspace/decompiled/.

usage:
  python3 tools/show_fn.py 'SuperApplication::init()'          # full body
  python3 tools/show_fn.py -l 'SuperTerm::read'                # list matches
  python3 tools/show_fn.py -m 40 'SshBridge::openSession'      # first 40 lines
"""
import os
import re
import sys

from project_paths import DECOMPILED

HDR = re.compile(r'^/\* ={5,} (.+?) ={5,} \*/\n/\* entry=([0-9a-f]+) size=(\d+) \*/$', re.M)


def main():
    args = sys.argv[1:]
    list_only = False
    maxlines = None
    if args and args[0] == '-l':
        list_only = True
        args.pop(0)
    elif args and args[0] == '-m':
        args.pop(0)
        maxlines = int(args.pop(0))
    if not args:
        print(__doc__)
        return
    pattern = args[0]

    if not DECOMPILED.is_dir():
        sys.exit('Missing workspace/decompiled/. See docs/reproduction.md to prepare local data.')

    hits = []
    for fn in sorted(os.listdir(DECOMPILED)):
        if not fn.endswith('.c'):
            continue
        text = (DECOMPILED / fn).read_text(errors='replace')
        matches = list(HDR.finditer(text))
        for i, m in enumerate(matches):
            if pattern not in m.group(1):
                continue
            end = matches[i + 1].start() if i + 1 < len(matches) else len(text)
            hits.append((fn, m.group(1), m.group(2), m.group(3), text[m.start():end]))
    if not hits:
        print(f'no match for {pattern!r}')
        return
    if list_only:
        for fn, name, addr, size, _ in hits:
            print(f'{fn:28s} {addr} {size:>6s}  {name}')
        print(f'({len(hits)} matches)')
        return
    fn, name, addr, size, body = hits[0]
    lines = body.rstrip('\n').split('\n')
    if maxlines:
        lines = lines[:maxlines]
    print(f'/* file: {fn} */')
    print('\n'.join(lines))


if __name__ == '__main__':
    main()
