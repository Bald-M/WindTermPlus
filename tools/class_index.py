#!/usr/bin/env python3
"""Generate workspace/decompiled/_index.md: function counts, sizes and entry points.

usage: python3 tools/class_index.py [decompiled_dir]
"""
import os
import re
import sys

from project_paths import DECOMPILED

HDR = re.compile(r'^/\* ={5,} (.+?) ={5,} \*/$', re.M)


def main():
    dec = sys.argv[1] if len(sys.argv) > 1 else DECOMPILED
    rows = []
    total = 0
    for fn in sorted(os.listdir(dec)):
        if not fn.endswith('.c'):
            continue
        path = os.path.join(dec, fn)
        text = open(path, errors='replace').read()
        names = [m.group(1) for m in HDR.finditer(text)]
        total += len(names)
        rows.append((len(names), os.path.getsize(path), fn[:-2], names))
    rows.sort(reverse=True)
    out = [f'# decompiled/ 索引（{len(rows)} 个类文件，{total} 个函数）', '',
           '| 函数数 | 文件大小 | 文件 | 主要入口 |', '|---:|---:|---|---|']
    for n, size, label, names in rows:
        heads = ', '.join(names[:6])
        if len(names) > 6:
            heads += f' … (+{len(names) - 6})'
        out.append(f'| {n} | {size / 1024:.0f} KB | `{label}.c` | {heads} |')
    with open(os.path.join(dec, '_index.md'), 'w') as f:
        f.write('\n'.join(out) + '\n')
    print(f'{len(rows)} files, {total} functions -> {dec}/_index.md')


if __name__ == '__main__':
    main()
