#!/usr/bin/env python3
"""Merge workspace/decompiled_run/_parts/*.c.part into readable per-class files.

- every mangled symbol (``__ZN...``) is renamed to its Itanium-demangled form,
  sanitized into a C identifier (``AddressBar::AddressBar`` -> ``AddressBar__AddressBar``)
- ``func_0x<addr>`` call targets are resolved through the symbol table
- functions are sorted by entry address and deduplicated by address
- one output file per class under workspace/decompiled/, with a banner and a function index
- _names.tsv records sanitized-identifier -> original demangled name

usage: python3 tools/beautify.py [srcdir] [outdir]
"""
import hashlib
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict

from project_paths import DECOMPILED, PARTS_RUN, SYMBOL_TABLE

MANGLE = re.compile(r'_?_Z[A-Za-z0-9_]+')
FUNC_REF = re.compile(r'\bfunc_0x([0-9a-fA-F]+)\b')
DATA_REF = re.compile(
    r'\b(?:(UNK|DAT|PTR|FUN)_)?(_*_Z[A-Za-z0-9_]*?)_([0-9a-f]{8,16})(?!\w)')
STR_REF = re.compile(r'\b([su])_([A-Za-z0-9_]{1,60}?)_([0-9a-f]{8,16})(?!\w)')
REC_HDR = re.compile(
    r'/\* ={5,} (?P<name>.+?) ={5,} \*/\n'
    r'/\* entry=(?P<addr>[0-9a-fA-F]+) size=(?P<size>\d+) \*/\n')
MAX_IDENT = 72


def sanitize(demangled):
    """Demangled C++ signature -> a stable, readable C identifier.

    The trailing argument list, cv-qualifiers and template arguments are
    dropped; lambdas and operators are renamed so two different signatures
    never collapse into one identifier by accident.
    """
    head = demangled.strip()
    for q in (' const volatile', ' const', ' volatile', ' &&', ' &'):
        while head.endswith(q):
            head = head[: -len(q)].rstrip()
    depth = 0
    cut = -1
    for i in range(len(head) - 1, -1, -1):
        ch = head[i]
        if ch == ')':
            depth += 1
        elif ch == '(':
            depth -= 1
            if depth == 0:
                cut = i
                break
    if cut > 0:
        head = head[:cut]
    head = head.replace('::~', '::dtor_')
    head = head.replace('operator()', 'operator call')
    head = head.replace('operator[]', 'operator index')
    head = re.sub(r'::\$(\d+)', lambda m: '__lambda' + m.group(1), head)
    head = head.replace('()', '')
    head = re.sub(r'::operator\s*', '__op_', head)
    out = []
    depth = 0
    for ch in head:
        if ch == '<':
            depth += 1
            continue
        if ch == '>':
            depth -= 1
            continue
        if depth:
            continue
        out.append(ch)
    ident = ''.join(out).replace('::', '__')
    ident = re.sub(r'[^A-Za-z0-9_]', '_', ident)
    ident = re.sub(r'_+', '_', ident).strip('_')
    if not ident:
        ident = 'sym'
    if ident[0].isdigit():
        ident = '_' + ident
    if len(ident) > MAX_IDENT:
        h = hashlib.md5(ident.encode()).hexdigest()[:6]
        ident = ident[:MAX_IDENT - 7].rstrip('_') + '_' + h
    return ident


def param_tag(demangled):
    """Compact type tag for the argument list, used to tell overloads apart."""
    s = demangled.strip()
    for q in (' const volatile', ' const', ' volatile', ' &&', ' &'):
        while s.endswith(q):
            s = s[: -len(q)].rstrip()
    depth = 0
    start = -1
    for i in range(len(s) - 1, -1, -1):
        if s[i] == ')':
            depth += 1
        elif s[i] == '(':
            depth -= 1
            if depth == 0:
                start = i
                break
    if start < 0:
        return 'void'
    args, depth, cur = [], 0, ''
    for ch in s[start + 1:-1]:
        if ch in '<([':
            depth += 1
        elif ch in '>)]':
            depth -= 1
        if ch == ',' and depth == 0:
            args.append(cur)
            cur = ''
            continue
        cur += ch
    args.append(cur)
    parts = []
    for a in args:
        a = a.strip()
        if not a:
            continue
        a = a.split('=')[0]
        a = re.sub(r'<.*', '', a)
        a = a.replace('const', ' ').replace('&', ' ').replace('*', ' ').replace('volatile', ' ')
        a = a.split('::')[-1].strip()
        a = re.sub(r'[^A-Za-z0-9_]', '', a) or 'arg'
        parts.append(a)
    tag = '_'.join(parts) if parts else 'void'
    return tag[:40]


def load_symbols():
    addr2dem = {}
    addr2func = {}
    mangled2dem = {}
    addr_alias = {}
    for line in open(SYMBOL_TABLE, errors='replace'):
        parts = line.rstrip('\n').split('\t')
        if len(parts) != 4:
            continue
        addr, typ, mangled, demangled = parts
        if mangled.startswith('__Z'):
            mangled2dem.setdefault(mangled[1:], demangled)
        elif mangled.startswith('_Z'):
            mangled2dem.setdefault(mangled, demangled)
        if not addr:
            continue
        key = addr.lstrip('0').lower() or '0'
        addr2dem.setdefault(key, demangled)
        aliases = addr_alias.setdefault(key, [])
        if demangled not in aliases and len(aliases) < 8:
            aliases.append(demangled)
        if typ in ('t', 'T'):
            addr2func[key] = demangled
    return addr2dem, addr2func, mangled2dem, addr_alias


def data_ident(dem, ident):
    """Pseudo-symbol demangled name -> short readable identifier."""
    for prefix in ('vtable for ', 'VTT for ', 'typeinfo name for ', 'typeinfo for ',
                   'guard variable for ', 'construction vtable for '):
        if dem.startswith(prefix):
            tail = dem[len(prefix):].split('(')[0]
            tag = ('vtable' if 'vtable' in prefix else
                   'typeinfo' if 'typeinfo' in prefix else
                   'guard' if 'guard' in prefix else 'VTT')
            return sanitize(tag + '_' + tail.replace('<', '_').replace('>', ''))
    return ident(dem)


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else PARTS_RUN
    out = sys.argv[2] if len(sys.argv) > 2 else DECOMPILED
    parts_dir = os.path.join(src, '_parts')
    addr2dem, addr2func, mangled2dem, addr_alias = load_symbols()

    ident_of = {}          # sanitized -> demangled
    dem_to_ident = {}
    collisions = [0]

    def ident(dem):
        i = dem_to_ident.get(dem)
        if i is None:
            i = sanitize(dem)
            if i in ident_of and ident_of[i] != dem:
                # overload: disambiguate with the argument types, then a hash
                collisions[0] += 1
                i = f'{i}__{param_tag(dem)}'
                if len(i) > MAX_IDENT:
                    i = i[:MAX_IDENT - 7].rstrip('_') + '_' + \
                        hashlib.md5(dem.encode()).hexdigest()[:6]
                if i in ident_of and ident_of[i] != dem:
                    i = i[:MAX_IDENT - 5] + hashlib.md5(dem.encode()).hexdigest()[:4]
            dem_to_ident[dem] = i
            ident_of.setdefault(i, dem)
        return i

    def rename(text):
        # 1) mangled symbol tokens (definitions and call sites)
        def msub(m):
            tok = m.group(0)
            keys = [tok]
            if tok.startswith('__Z'):
                keys.append(tok[1:])
            elif tok.startswith('_Z'):
                keys.append('_' + tok)
            dem = None
            for k in keys:
                if k in mangled2dem:
                    dem = mangled2dem[k]
                    break
            if dem is None:
                return tok
            return ident(dem)
        text = MANGLE.sub(msub, text)

        # 2) unresolved call targets -> symbol at that address
        def fsub(m):
            addr = m.group(1).lstrip('0').lower() or '0'
            dem = addr2func.get(addr) or addr2dem.get(addr)
            if dem is None:
                return m.group(0)
            return ident(dem)
        text = FUNC_REF.sub(fsub, text)

        # 3) data labels that carry the mangled name plus the address suffix
        def dsub(m):
            pre, sym, addr = m.group(1), m.group(2), m.group(3)
            dem = None
            for k in (sym, sym[1:] if sym.startswith('__') else None,
                      '_' + sym if sym.startswith('_Z') else None):
                if k and k in mangled2dem:
                    dem = mangled2dem[k]
                    break
            key = addr.lstrip('0').lower() or '0'
            if dem is None:
                dem = addr2dem.get(key)
            if dem is None:
                return m.group(0)
            i = data_ident(dem, ident)
            return (pre + '_' + i) if pre else i
        text = DATA_REF.sub(dsub, text)

        # 4) string literal labels s_<text>_<addr> -> s_<text>
        def ssub(m):
            kind, s, addr = m.group(1), m.group(2), m.group(3)
            key = addr.lstrip('0').lower() or '0'
            if key not in addr2dem:
                return m.group(0)
            return f'{kind}_{sanitize(s)}'
        return STR_REF.sub(ssub, text)

    records = defaultdict(dict)   # label -> addr -> (name, size, body)
    dupes = 0
    # symbols missing from the in-binary table (lambdas, template instantiations
    # that nm did not carry) are resolved with a single c++filt pass
    unknown = set()
    for fn in sorted(os.listdir(parts_dir)):
        if not fn.endswith('.c.part'):
            continue
        for tok in MANGLE.findall(open(os.path.join(parts_dir, fn), errors='replace').read()):
            if tok not in mangled2dem and tok.lstrip('_') not in mangled2dem:
                unknown.add(tok)
    if unknown:
        p = subprocess.run(['c++filt'], input='\n'.join(sorted(unknown)), text=True,
                           capture_output=True, check=False)
        dem_lines = p.stdout.splitlines()
        extra = 0
        for tok, dem in zip(sorted(unknown), dem_lines):
            if dem and dem != tok:
                mangled2dem[tok] = dem
                extra += 1
        print(f'c++filt resolved {extra}/{len(unknown)} extra symbols')

    for fn in sorted(os.listdir(parts_dir)):
        if not fn.endswith('.c.part'):
            continue
        label = fn[:-len('.c.part')]
        text = open(os.path.join(parts_dir, fn), errors='replace').read()
        pos = 0
        hits = list(REC_HDR.finditer(text))
        for i, m in enumerate(hits):
            end = hits[i + 1].start() if i + 1 < len(hits) else len(text)
            body = text[m.end():end].strip('\n')
            addr = m.group('addr').lstrip('0').lower() or '0'
            rec = (m.group('name'), int(m.group('size')), body)
            prev = records[label].get(addr)
            if prev is not None:
                dupes += 1
                if prev[1] >= rec[1]:
                    continue
            records[label][addr] = rec

    os.makedirs(out, exist_ok=True)
    written = 0
    total_fn = 0
    for label, recs in records.items():
        banner = [
            f'/* ==== {label} ==== {len(recs)} functions, Ghidra 12.2 headless pseudocode '
            f'(no DWARF, no struct layouts) ==== */',
            '/* Identifiers are sanitized demangled C++ names (Class::method -> Class__method). '
            'The original demangled signature is kept in the comment above each function. */',
        ]
        lines = []
        index = []
        for addr in sorted(recs, key=lambda a: int(a, 16)):
            name, size, body = recs[addr]
            body = rename(body)
            lines.append('')
            lines.append(f'/* ================= {name} ================= */')
            lines.append(f'/* entry={addr} size={size} */')
            aliases = [a for a in addr_alias.get(addr, []) if a != name]
            if aliases:
                shown = ', '.join(aliases[:5])
                more = '' if len(aliases) <= 5 else f' (+{len(aliases) - 5})'
                lines.append(f'/* aliases (identical-code folded at this address): {shown}{more} */')
            lines.append(body)
            index.append((addr, name, size))
        toc = '/* functions: ' + ', '.join(f'{n}@{a}' for a, n, _ in index) + ' */'
        path = os.path.join(out, label + '.c')
        with open(path, 'w') as f:
            f.write('\n'.join(banner) + '\n')
            f.write(toc + '\n')
            f.write('\n'.join(lines) + '\n')
        written += 1
        total_fn += len(recs)

    names_path = os.path.join(out, '_names.tsv')
    with open(names_path, 'w') as f:
        f.write('identifier\tdemangled\n')
        for i in sorted(ident_of):
            f.write(f'{i}\t{ident_of[i]}\n')
    print(f'files={written} functions={total_fn} duplicates_dropped={dupes} '
          f'identifiers={len(ident_of)} name_collisions={collisions[0]}')
    print(f'wrote {names_path}')


if __name__ == '__main__':
    main()
