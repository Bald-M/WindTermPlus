#!/usr/bin/env python3
"""Build a class/method inventory from the demangled symbol table of WindTerm."""
import json
import re
import sys
from collections import Counter, defaultdict

EXTERN = (
    "std::", "boost::", "__gnu_cxx::", "llvm::", "Qt", "Q", "Json::", "YAML::",
    "spdlog::", "fmt::", "Pcre2::", "Onigmo", "onig", "Ssh::", "Sftp::",
    "libssh", "sqlite", "openssl", "zlib", "TerminalCharset",
)

LINE = re.compile(r"^[0-9a-f]*\s*[-]?\s*[A-Za-z]?\s*(.*)$")


def split_class(name):
    """name = 'Foo::Bar::baz' -> ('Foo::Bar', 'baz'); 'foo' -> ('', 'foo')"""
    if "::" not in name:
        return "", name
    parts = name.split("::")
    return "::".join(parts[:-1]), parts[-1]


def load(path):
    out = []
    with open(path, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            line = raw.rstrip("\n")
            if not line.strip():
                continue
            out.append(line)
    return out


def main(path):
    classes = defaultdict(set)
    free = set()
    ns = Counter()
    for sym in load(path):
        # skip data-ish symbols
        head = sym.split("(", 1)[0]
        head = head.split("<", 1)[0] if "operator" not in head else head
        cls, fn = split_class(head)
        if not cls:
            free.add(fn)
            continue
        ns[cls.split("::")[0]] += 1
        classes[cls].add(fn)
    data = {
        "class_count": len(classes),
        "classes": {k: sorted(v) for k, v in sorted(classes.items())},
        "free_functions": sorted(free),
        "top_namespaces": ns.most_common(80),
    }
    json.dump(data, open(path + ".inventory.json", "w"), indent=1)
    print("classes:", len(classes), "free:", len(free))
    for k, v in ns.most_common(40):
        print(f"{v:6d}  {k}")


if __name__ == "__main__":
    main(sys.argv[1])
