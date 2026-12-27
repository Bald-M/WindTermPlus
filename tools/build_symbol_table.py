#!/usr/bin/env python3
"""Rebuild workspace/meta/symbols_addr.tsv from `nm -p` output + c++filt.

TSV columns: addr(16 hex, lowercase, no 0x) <TAB> type <TAB> mangled <TAB> demangled
Undefined symbols keep an empty addr.  posix-format nm output is used because
mangled names never contain spaces, so no column alignment guessing is needed.
"""
import subprocess
import sys

from project_paths import SYMBOLS, SYMBOL_TABLE


def main():
    rows = []
    for line in open(SYMBOLS / 'nm_posix.txt', errors='replace'):
        line = line.rstrip('\n')
        if not line.strip():
            continue
        f = line.split()
        if len(f) >= 3:
            addr, typ, name = f[0], f[1], ' '.join(f[2:])
        elif len(f) == 2:
            # undefined symbol: nm -p prints only "type name"
            addr, typ, name = '', f[0], f[1]
        else:
            continue
        rows.append((addr.lower(), typ, name))

    names = [r[2] for r in rows]
    p = subprocess.run(['c++filt'], input='\n'.join(names), text=True,
                       capture_output=True, check=False)
    dem = p.stdout.splitlines()
    if len(dem) != len(names):
        print(f'warn: c++filt returned {len(dem)} lines for {len(names)} names',
              file=sys.stderr)

    SYMBOL_TABLE.parent.mkdir(parents=True, exist_ok=True)
    with open(SYMBOL_TABLE, 'w') as f:
        for i, (addr, typ, name) in enumerate(rows):
            d = dem[i] if i < len(dem) else name
            f.write(f'{addr}\t{typ}\t{name}\t{d}\n')
    print(f'rows={len(rows)} -> {SYMBOL_TABLE}')


if __name__ == '__main__':
    main()
