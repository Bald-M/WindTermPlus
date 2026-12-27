#!/usr/bin/env python3
"""Build the Ghidra decompile target list.

Output: workspace/targets/decompile_targets.tsv       (addr <TAB> label <TAB> demangled)
        workspace/targets/targets_summary.txt
        workspace/targets/decompile_targets_all.tsv   (--all)

Default mode keeps WindTerm-owned code (own classes, `Ssh::*`, Qt functor
trampolines, static initialisers, `main`).  `--all` additionally emits every
remaining defined function address, bucketed by its top-level namespace
(`foreign_std`, `foreign_qt`, `foreign_boost`, ...), so the corpus can claim
full address coverage of the binary's function table.

Duplicate addresses (aliases, C1/C2 ctor pairs, ICF folding) collapse to one row.
"""
import json
import re
import sys
from collections import Counter, defaultdict

from coverage import is_own, class_of, PSEUDO
from project_paths import INVENTORY, SYMBOL_TABLE, TARGETS

# libssh wrappers are compiled into the main binary (not the dylib) and are the
# transport every session goes through, so they are decompiled as well.
EXTRA_CLASS_PREFIXES = ('Ssh::', 'QtPrivate::QFunctorSlotObject', 'QtPrivate::FunctorCall')
# translation-unit static initialisers + the C entry point
EXTRA_NAME_PREFIXES = ('GLOBAL__sub_I_',)
EXTRA_NAMES = ('_main',)


def label_for(cls):
    """Class -> file label.  Nested/templated parts collapse to underscores."""
    out = []
    depth = 0
    for ch in cls:
        if ch == '<':
            depth += 1
            continue
        if ch == '>':
            depth -= 1
            continue
        if depth:
            continue
        out.append(ch)
    name = ''.join(out).replace('::', '__')
    name = re.sub(r'[^A-Za-z0-9_]', '_', name)
    return name or 'misc'


FOREIGN_BUCKETS = (
    ('std', 'foreign_std'),
    ('boost', 'foreign_boost'),
    ('btree', 'foreign_boost'),
    ('Json', 'foreign_json'),
    ('YAML', 'foreign_yaml'),
    ('spdlog', 'foreign_spdlog'),
    ('fmt', 'foreign_fmt'),
)


def bucket(cls):
    """Bucket for a function outside WindTerm's own code."""
    if cls is None:
        return 'foreign_free'
    if any(cls.startswith(p) for p in PSEUDO):
        return 'foreign_thunks'
    top = cls.split('<')[0].split('::')[0]
    for prefix, name in FOREIGN_BUCKETS:
        if top.startswith(prefix):
            return name
    if top.startswith('Qt') or (len(top) > 1 and top[0] == 'Q' and top[1].isupper()):
        return 'foreign_qt'
    return 'foreign_misc'


def main():
    all_mode = '--all' in sys.argv
    inv_classes = set(json.load(open(INVENTORY))['classes'])
    rows = {}
    per_class = Counter()
    skipped = Counter()
    free_own = []
    for line in open(SYMBOL_TABLE, errors='replace'):
        parts = line.rstrip('\n').split('\t')
        if len(parts) != 4:
            continue
        addr, typ, mangled, demangled = parts
        if typ not in ('t', 'T') or not addr:
            continue
        addr = addr.lstrip('0').lower() or '0'
        cls = class_of(demangled)
        if cls is not None and any(cls.startswith(p) for p in EXTRA_CLASS_PREFIXES):
            label = label_for(cls)
            if addr not in rows:
                rows[addr] = (label, demangled)
                per_class[label] += 1
            continue
        if any(p in demangled for p in EXTRA_NAME_PREFIXES) or demangled in EXTRA_NAMES:
            label = 'main' if demangled in EXTRA_NAMES else 'global_static_init'
            if addr not in rows:
                rows[addr] = (label, demangled)
                per_class[label] += 1
            continue
        if cls is None:
            # free function: keep it only when the namespace is WindTerm's own
            ns = demangled.split('(')[0].rsplit('::', 1)[0] if '::' in demangled.split('(')[0] else ''
            top = ns.split('::')[0]
            if top and top in inv_classes and is_own(ns):
                free_own.append((addr, demangled))
            elif all_mode:
                label = 'foreign_free'
                if addr not in rows:
                    rows[addr] = (label, demangled)
                    per_class[label] += 1
            else:
                skipped['free/foreign'] += 1
            continue
        if any(cls.startswith(p) for p in PSEUDO):
            if all_mode and addr not in rows:
                label = bucket(cls)
                rows[addr] = (label, demangled)
                per_class[label] += 1
            else:
                skipped['pseudo'] += 1
            continue
        if not is_own(cls):
            if all_mode and addr not in rows:
                label = bucket(cls)
                rows[addr] = (label, demangled)
                per_class[label] += 1
            else:
                skipped['foreign'] += 1
            continue
        label = label_for(cls)
        if addr in rows:
            continue
        rows[addr] = (label, demangled)
        per_class[label] += 1

    # free functions of own namespaces -> grouped by their namespace
    for addr, demangled in free_own:
        if addr in rows:
            continue
        ns = demangled.split('(')[0].rsplit('::', 1)[0]
        label = label_for(ns) + '__fn'
        rows[addr] = (label, demangled)
        per_class[label] += 1

    TARGETS.mkdir(parents=True, exist_ok=True)
    out_name = 'decompile_targets_all.tsv' if all_mode else 'decompile_targets.tsv'
    with open(TARGETS / out_name, 'w') as f:
        for addr, (label, demangled) in sorted(rows.items(), key=lambda kv: int(kv[0], 16)):
            f.write(f'{addr}\t{label}\t{demangled}\n')

    with open(TARGETS / 'targets_summary.txt', 'w') as f:
        f.write(f'targets: {len(rows)}  labels: {len(per_class)}\n')
        for label, n in per_class.most_common():
            f.write(f'{n:5d}  {label}\n')
        f.write('\nskipped:\n')
        for k, v in skipped.most_common():
            f.write(f'{v:6d}  {k}\n')

    print(f'{out_name}: targets={len(rows)} labels={len(per_class)}')
    print('skipped:', dict(skipped))
    print('top labels:')
    for label, n in per_class.most_common(15):
        print(f'{n:5d}  {label}')


if __name__ == '__main__':
    main()
