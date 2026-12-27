# Decompile every function symbol whose demangled name matches one of the
# given substrings. Designed for imports done with -noanalysis (Mach-O with a
# full symbol table), so it creates function objects itself.
#
# Headless usage:
#   -postScript DecompileSymbols.py <patterns.txt> <outdir>
#
# patterns.txt lines: "label|substring" (substring match on the demangled name)

import os
import re

from ghidra.app.decompiler import DecompInterface
from ghidra.program.model.symbol import SymbolType, SymbolUtilities
from ghidra.program.model.listing import Function
from ghidra.util.task import ConsoleTaskMonitor

args = getScriptArgs()
patterns_path = args[0]
out_dir = args[1]

patterns = []
fh = open(patterns_path, "r")
for line in fh:
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    if "|" in line:
        label, pat = line.split("|", 1)
    else:
        label, pat = "misc", line
    patterns.append((label.strip(), pat.strip()))
fh.close()

if not os.path.isdir(out_dir):
    os.makedirs(out_dir)

ifc = DecompInterface()
ifc.openProgram(currentProgram)
monitor = ConsoleTaskMonitor()
fm = currentProgram.getFunctionManager()
af = currentProgram.getAddressFactory()
listing = currentProgram.getListing()

handles = {}
seen = 0
ok = 0

for sym in currentProgram.getSymbolTable().getAllSymbols(True):
    if monitor.isCancelled():
        break
    name = sym.getName()
    try:
        demangled = SymbolUtilities.getDemangledName(name)
        if demangled is not None and len(demangled) > 0:
            name = demangled
    except Exception:
        pass

    label = None
    for lab, pat in patterns:
        if pat in name:
            label = lab
            break
    if label is None:
        continue

    if sym.getSymbolType() != SymbolType.FUNCTION:
        continue

    addr = sym.getAddress()
    fn = fm.getFunctionAt(addr)
    if fn is None:
        try:
            disassemble(addr)
        except Exception:
            pass
        try:
            fn = createFunction(addr, None)
        except Exception:
            fn = fm.getFunctionAt(addr)
    if fn is None:
        continue
    seen += 1
    res = ifc.decompileFunction(fn, 60, monitor)
    if not res.decompileCompleted():
        continue
    ok += 1
    if label not in handles:
        path = os.path.join(out_dir, re.sub(r"[^A-Za-z0-9_.-]", "_", label) + ".c")
        handles[label] = open(path, "w")
    h = handles[label]
    h.write("\n/* ================= %s ================= */\n" % name)
    h.write("/* entry=%s size=%d */\n" % (addr, fn.getBody().getNumAddresses()))
    h.write(res.getDecompiledFunction().getC())
    h.write("\n")

for h in handles.values():
    h.close()

println("matched=%d decompiled=%d groups=%d" % (seen, ok, len(handles)))
