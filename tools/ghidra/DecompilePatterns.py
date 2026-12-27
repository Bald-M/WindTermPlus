# Decompile functions of interest from the active Ghidra program.
# Usage (headless): -postScript DecompilePatterns.py <patterns.txt> <outdir>
#
# patterns.txt: one pattern per line, "label|substring" (substring match on the
# demangled symbol name). A function is decompiled when any substring matches;
# output is grouped per label.
#
# Works under both Jython (Ghidra < 12 style) and PyGhidra (Python 3 bridge);
# only Ghidra's own API (Java classes) and GhidraScript helpers are used.

import os
import re

from ghidra.app.decompiler import DecompInterface
from ghidra.util.task import ConsoleTaskMonitor

args = getScriptArgs()
patterns_path = args[0]
out_dir = args[1]

patterns = []
f = open(patterns_path, "r")
for line in f:
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    if "|" in line:
        label, pat = line.split("|", 1)
    else:
        label, pat = "misc", line
    patterns.append((label.strip(), pat.strip()))
f.close()

if not os.path.isdir(out_dir):
    os.makedirs(out_dir)

ifc = DecompInterface()
ifc.openProgram(currentProgram)
monitor = ConsoleTaskMonitor()

handles = {}
fm = currentProgram.getFunctionManager()
fn_iter = fm.getFunctions(True)
count = 0
written = 0

for fn in fn_iter:
    if monitor.isCancelled():
        break
    name = fn.getName()
    try:
        # Ghidra keeps the mangled name; use the demangled form when present.
        from ghidra.program.model.symbol import SymbolUtilities

        demangled = SymbolUtilities.getDemangledName(fn.getName())
        if demangled is not None:
            name = demangled
    except Exception:
        pass
    full = name + " @ " + str(fn.getEntryPoint())
    label = None
    for lab, pat in patterns:
        if pat in name:
            label = lab
            break
    if label is None:
        continue
    count += 1
    res = ifc.decompileFunction(fn, 45, monitor)
    if not res.decompileCompleted():
        continue
    code = res.getDecompiledFunction().getC()
    key = label
    if key not in handles:
        path = os.path.join(out_dir, re.sub(r"[^A-Za-z0-9_.-]", "_", key) + ".c")
        handles[key] = open(path, "w")
    h = handles[key]
    h.write("\n/* ===== %s ===== */\n" % full)
    h.write("/* entry: %s  size: %d bytes */\n" % (fn.getEntryPoint(), fn.getBody().getNumAddresses()))
    h.write(code)
    h.write("\n")
    written += 1

for h in handles.values():
    h.close()

println("matched functions: %d, decompiled: %d, groups: %d" % (count, written, len(handles)))
