#!/usr/bin/env python3
"""Parse WindTerm JSON-ish config files that allow // and /* */ comments."""
import json
import sys


def strip_comments(text):
    out = []
    i, n = 0, len(text)
    in_str = False
    quote = ""
    while i < n:
        c = text[i]
        if in_str:
            out.append(c)
            if c == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if c == quote:
                in_str = False
            i += 1
            continue
        if c == '"':
            in_str = True
            quote = c
            out.append(c)
            i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                i += 1
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def load(path):
    raw = open(path, encoding="utf-8", errors="replace").read()
    return json.loads(strip_comments(raw), strict=False)


if __name__ == "__main__":
    data = load(sys.argv[1])
    print(len(data))
