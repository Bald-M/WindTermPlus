#!/usr/bin/env python3
"""Compare class inventory to decompiled headers and write workspace/coverage.tsv.

usage: python3 tools/coverage.py [decompiled_dir]
"""
import json
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict

from project_paths import COVERAGE, DECOMPILED, INVENTORY, SYMBOL_TABLE

HDR = re.compile(r'^/\* =+ (.+?) =+ \*/$')

# pseudo-symbol prefixes that are not real classes
PSEUDO = (
    'vtable for ', 'VTT for ', 'typeinfo for ', 'typeinfo name for ',
    'guard variable for ', 'non-virtual thunk to ', 'virtual thunk to ',
    'construction vtable for ', 'transaction clone for ', 'covariant return thunk to ',
    'reference temporary for ',
)
# third-party / system namespaces
FOREIGN = (
    'std', 'boost', 'Qt', 'QtPrivate', 'QtMetaTypePrivate', 'btree', 'Json',
    'YAML', 'spdlog', 'fmt', 'onig', 'Ssh', 'Ssl', 'Socket', 'Sftp', 'GSS',
    'PCRE', 'pcre2', 'Global', 'anonymous', 'decltype',
)
FOREIGN_PREFIX = ('_', '__', 'operator', 'Q_', 'qt_', 'qtMetaType', 'qFloat', 'qstring')


def load_demangle():
    m2d = {}
    with open(SYMBOL_TABLE, errors='replace') as f:
        for line in f:
            parts = line.rstrip('\n').split('\t')
            if len(parts) != 4:
                continue
            _, _, mangled, demangled = parts
            if mangled.startswith('_Z'):
                m2d.setdefault(mangled, demangled)
            elif mangled.startswith('__Z'):
                m2d.setdefault(mangled[1:], demangled)
    return m2d


def demangle_many(names):
    """c++filt in one batch for names missing from the symbol map."""
    if not names:
        return {}
    p = subprocess.run(['c++filt'], input='\n'.join(names), text=True,
                       capture_output=True, check=False)
    out = p.stdout.splitlines()
    return {n: (out[i] if i < len(out) else n) for i, n in enumerate(names)}


def class_of(demangled):
    """'Foo::bar(int)' -> 'Foo'; drops return type / template args of the class."""
    head = demangled.split('(')[0]
    if '::' not in head:
        return None
    cls = head.rsplit('::', 1)[0]
    return cls


def is_own(cls):
    if any(cls.startswith(p) for p in PSEUDO):
        return False
    top = cls.split('::')[0]
    if top in FOREIGN or top.startswith(FOREIGN_PREFIX):
        return False
    if '<' in top:  # template instantiations of foreign containers
        base = top.split('<')[0]
        if base in FOREIGN:
            return False
    # Qt classes and container instantiations: QList<...>, QHash<...>, QByteArray
    if re.match(r'^Q[A-Z]', top):
        return False
    return True


def function_address_report(dec):
    """Binary function-address coverage: defined t/T symbols vs decompiled entries."""
    defined = set()
    for line in open(SYMBOL_TABLE, errors='replace'):
        parts = line.rstrip('\n').split('\t')
        if len(parts) == 4 and parts[0] and parts[1] in ('t', 'T'):
            defined.add(parts[0].lstrip('0').lower() or '0')
    seen = set()
    ent = re.compile(r'/\* entry=([0-9a-fA-F]+) size=(\d+) \*/')
    for fn in os.listdir(dec):
        if fn.endswith('.c'):
            for m in ent.finditer(open(os.path.join(dec, fn), errors='replace').read()):
                seen.add(m.group(1).lower())
    hit = defined & seen
    print(f'function addresses: defined={len(defined)}  decompiled={len(hit)}  '
          f'coverage={100.0 * len(hit) / max(len(defined), 1):.1f}%  '
          f'missing={len(defined - seen)}')
    return defined, hit


def main():
    dec = sys.argv[1] if len(sys.argv) > 1 else DECOMPILED
    inv = json.load(open(INVENTORY))['classes']
    m2d = load_demangle()

    headers = defaultdict(list)  # class -> [(mangled, demangled, file)]
    unknown = []
    for fn in sorted(os.listdir(dec)):
        if not fn.endswith('.c'):
            continue
        for line in open(os.path.join(dec, fn), errors='replace'):
            m = HDR.match(line.rstrip('\n'))
            if not m:
                continue
            sym = m.group(1)
            headers[sym].append(fn)
    missing = [s for s in headers if s not in m2d]
    m2d.update(demangle_many(missing))

    covered = Counter()
    files_of = defaultdict(set)
    for sym, fns in headers.items():
        d = m2d.get(sym, sym)
        cls = class_of(d)
        if cls is None:
            unknown.append(sym)
            continue
        covered[cls] += 1
        files_of[cls].update(fns)

    function_address_report(dec)
    own = {c: len(ms) for c, ms in inv.items() if is_own(c)}
    rows = sorted(((own[c], covered.get(c, 0), c) for c in own), reverse=True)
    tot_inv = sum(own.values())
    tot_cov = sum(min(cov, inv) for inv, cov, _ in rows)
    print(f'own classes: {len(own)}  inventory functions: {tot_inv}  '
          f'decompiled headers: {sum(covered.values())}  matched-in-own: {tot_cov}  '
          f'({100.0 * tot_cov / max(tot_inv, 1):.1f}%)')
    print(f'unknown headers (no class): {len(unknown)}')
    print()
    zero = [r for r in rows if r[1] == 0]
    print(f'classes with no decompiled function: {len(zero)}')
    print(f'{"inv":>4} {"done":>4}  class')
    for inv_n, cov_n, c in rows:
        if inv_n < 4:
            continue
        flag = '   ' if cov_n >= inv_n * 0.8 else ('!! ' if cov_n else '-- ')
        print(f'{flag}{inv_n:4d} {cov_n:4d}  {c}')
    with open(COVERAGE, 'w') as f:
        f.write('inventory\tdecompiled\tclass\tfiles\n')
        for inv_n, cov_n, c in rows:
            f.write(f'{inv_n}\t{cov_n}\t{c}\t{",".join(sorted(files_of.get(c, [])))}\n')
    print(f'\nwrote {COVERAGE}')


if __name__ == '__main__':
    main()
