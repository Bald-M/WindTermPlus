// Decompile every function symbol whose demangled name matches one of the given
// substrings. Intended for imports done with -noanalysis (Mach-O with a full
// symbol table): function objects are created here on demand.
//
// Headless usage:
//   -postScript DecompileSymbols.java <patterns.txt> <outdir>
//
// patterns.txt lines: "label|substring" (substring match on the demangled name)

import java.io.File;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.Symbol;
import ghidra.program.model.symbol.SymbolIterator;
import ghidra.program.model.symbol.SymbolType;
import ghidra.app.util.demangler.DemangledObject;
import ghidra.app.util.demangler.DemanglerUtil;
import ghidra.util.task.ConsoleTaskMonitor;

public class DecompileSymbols extends GhidraScript {

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length < 2) {
            println("usage: DecompileSymbols.java <patterns.txt> <outdir>");
            return;
        }
        String patternsPath = args[0];
        String outDirPath = args[1];

        List<String[]> patterns = new ArrayList<>();
        for (String line : java.nio.file.Files.readAllLines(new File(patternsPath).toPath())) {
            line = line.trim();
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            int bar = line.indexOf('|');
            if (bar < 0) {
                patterns.add(new String[] { "misc", line });
            } else {
                patterns.add(new String[] { line.substring(0, bar).trim(), line.substring(bar + 1).trim() });
            }
        }

        File outDir = new File(outDirPath);
        if (!outDir.exists() && !outDir.mkdirs()) {
            println("cannot create " + outDirPath);
            return;
        }

        DecompInterface ifc = new DecompInterface();
        ifc.toggleCCode(true);
        ifc.toggleSyntaxTree(true);
        ifc.openProgram(currentProgram);

        ConsoleTaskMonitor monitor = new ConsoleTaskMonitor();
        Map<String, PrintWriter> writers = new LinkedHashMap<>();
        Set<Long> done = new HashSet<>();
        int matched = 0;
        int decompiled = 0;

        SymbolIterator it = currentProgram.getSymbolTable().getAllSymbols(true);
        while (it.hasNext() && !monitor.isCancelled()) {
            Symbol sym = it.next();
            Address symAddr = sym.getAddress();
            if (symAddr == null || symAddr.isExternalAddress()) {
                continue;
            }
            ghidra.program.model.mem.MemoryBlock blk =
                currentProgram.getMemory().getBlock(symAddr);
            if (blk == null || !blk.isExecute()) {
                continue;
            }
            String raw = sym.getName();
            String name = raw;
            try {
                String candidate = raw.startsWith("__Z") ? raw.substring(1) : raw;
                DemangledObject dem = DemanglerUtil.demangle(currentProgram, candidate);
                if (dem != null) {
                    String sig = dem.getSignature(false);
                    if (sig != null && sig.length() > 0) {
                        name = sig;
                    }
                }
            } catch (Exception e) {
                // leave the mangled name
            }
            // Itanium mangled names embed length-prefixed identifiers, so a
            // digits-stripped form still contains the readable class names.
            String stripped = raw.replaceAll("[0-9]+", "");

            String label = null;
            for (String[] p : patterns) {
                if (name.contains(p[1]) || stripped.contains(p[1].replace("::", ""))) {
                    label = p[0];
                    break;
                }
            }
            if (label == null) {
                continue;
            }

            Address addr = symAddr;
            Function fn = getFunctionAt(addr);
            if (fn == null) {
                try {
                    disassemble(addr);
                } catch (Exception e) {
                    // address not code or already disassembled
                }
                try {
                    fn = createFunction(addr, null);
                } catch (Exception e) {
                    fn = getFunctionAt(addr);
                }
            }
            if (fn == null) {
                continue;
            }
            if (!done.add(addr.getOffset())) {
                continue;
            }
            matched++;

            DecompileResults res = ifc.decompileFunction(fn, 60, monitor);
            if (!res.decompileCompleted()) {
                continue;
            }
            decompiled++;

            PrintWriter w = writers.get(label);
            if (w == null) {
                String safe = label.replaceAll("[^A-Za-z0-9_.-]", "_");
                w = new PrintWriter(new File(outDir, safe + ".c"));
                writers.put(label, w);
            }
            w.println();
            w.println("/* ================= " + name + " ================= */");
            w.println("/* entry=" + addr + " size=" + fn.getBody().getNumAddresses() + " */");
            w.println(res.getDecompiledFunction().getC());
        }

        for (PrintWriter w : writers.values()) {
            w.close();
        }
        println("matched=" + matched + " decompiled=" + decompiled + " groups=" + writers.size());
    }
}
