#!/usr/bin/env python3
"""Dump Qt5 QMetaObject string tables for named classes of WindTerm.

Finds `<Class>::staticMetaObject` in an `nm -C` dump, then decodes the
QMetaObject stringdata (class name, signal/slot names, parameter names,
Q_PROPERTY names and their types).

Usage: meta_dump.py <macho> <nm-demangled-file> <Class> [<Class> ...]
Writes workspace/meta/<Class>.meta.txt and prints a one-line summary per class.
"""
import re
import sys

from project_paths import META
from qmeta_strings import MachO, qstring


def find_metaobject(nm_file, cls):
    pat = re.compile(r"^([0-9a-f]{16}) [A-Za-z] " + re.escape(cls) + r"::staticMetaObject\b")
    for line in open(nm_file, encoding="utf-8", errors="replace"):
        m = pat.match(line.rstrip())
        if m:
            return int(m.group(1), 16)
    return None


def dump(mo, addr):
    sd = mo.u64(addr + 8)
    out = []
    miss = 0
    for i in range(1500):
        s = qstring(mo, sd + i * 24)
        if s is None:
            miss += 1
            if miss > 25:
                break
            continue
        miss = 0
        out.append(s)
    return out


def main():
    macho, nm_file = sys.argv[1], sys.argv[2]
    mo = MachO(macho)
    META.mkdir(parents=True, exist_ok=True)
    for cls in sys.argv[3:]:
        addr = find_metaobject(nm_file, cls)
        if addr is None:
            print(f"{cls}: staticMetaObject not found")
            continue
        strs = dump(mo, addr)
        path = META / (cls.replace("::", "_") + ".meta.txt")
        with open(path, "w") as fh:
            fh.write(f"# {cls} staticMetaObject @ {addr:#x}  ({len(strs)} strings)\n")
            for i, s in enumerate(strs):
                fh.write(f"[{i:3d}] {s}\n")
        print(f"{cls}: {len(strs)} strings -> {path}")


if __name__ == "__main__":
    main()
