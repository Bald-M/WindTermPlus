// Decompile a prepared function list and append the pseudocode to per-label
// files, resumably.
//
// Headless usage:
//   -process -noanalysis -scriptPath tools/ghidra -postScript DecompileList.java \
//       <targets.tsv> <outdir> [limit]
//
// targets.tsv lines: addr<TAB>label<TAB>demangled  (addr = lowercase hex, no 0x)
//
// Output layout (outdir):
//   _parts/<label>.c.part   pseudocode, appended in decompile order
//   _done.tsv               addr<TAB>label<TAB>size<TAB>status  (status = ok|fail)
// Re-running the same command picks up where the previous run stopped.

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.util.task.ConsoleTaskMonitor;

public class DecompileList extends GhidraScript {

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length < 2) {
            println("usage: DecompileList.java <targets.tsv> <outdir> [limit]");
            return;
        }
        String targetsPath = args[0];
        File outDir = new File(args[1]);
        int limit = args.length > 2 ? Integer.parseInt(args[2].trim()) : Integer.MAX_VALUE;

        File partsDir = new File(outDir, "_parts");
        if (!partsDir.exists() && !partsDir.mkdirs()) {
            println("cannot create " + partsDir);
            return;
        }
        File doneFile = new File(outDir, "_done.tsv");

        Set<String> ok = new HashSet<>();
        if (doneFile.exists()) {
            try (BufferedReader r = new BufferedReader(new FileReader(doneFile))) {
                String line;
                while ((line = r.readLine()) != null) {
                    String[] f = line.split("\t");
                    if (f.length >= 4 && "ok".equals(f[3])) {
                        ok.add(f[0]);
                    }
                }
            }
        }

        List<String[]> targets = new ArrayList<>();
        try (BufferedReader r = new BufferedReader(new FileReader(targetsPath))) {
            String line;
            while ((line = r.readLine()) != null) {
                line = line.replace("\r", "");
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t", 3);
                if (f.length < 3) {
                    continue;
                }
                if (ok.contains(f[0])) {
                    continue;
                }
                targets.add(f);
            }
        }
        println("pending targets=" + targets.size() + " already done=" + ok.size());

        DecompInterface ifc = new DecompInterface();
        ifc.toggleCCode(true);
        ifc.toggleSyntaxTree(false);
        ifc.openProgram(currentProgram);
        ConsoleTaskMonitor monitor = new ConsoleTaskMonitor();

        Map<String, PrintWriter> writers = new HashMap<>();
        PrintWriter doneW = new PrintWriter(new FileWriter(doneFile, true));
        int n = 0;
        int decompiled = 0;
        int failed = 0;
        long t0 = System.currentTimeMillis();

        for (String[] t : targets) {
            if (n >= limit || monitor.isCancelled()) {
                break;
            }
            n++;
            String addrStr = t[0];
            String label = t[1];
            String name = t[2];
            Address addr;
            try {
                addr = toAddr(Long.parseUnsignedLong(addrStr, 16));
            } catch (Exception e) {
                doneW.println(addrStr + "\t" + label + "\t0\tbadaddr");
                continue;
            }
            Function fn = getFunctionAt(addr);
            if (fn == null) {
                try {
                    disassemble(addr);
                } catch (Exception e) {
                    // already disassembled or not code
                }
                try {
                    fn = createFunction(addr, null);
                } catch (Exception e) {
                    fn = getFunctionAt(addr);
                }
            }
            if (fn == null) {
                failed++;
                doneW.println(addrStr + "\t" + label + "\t0\tfail");
                doneW.flush();
                continue;
            }
            DecompileResults res = ifc.decompileFunction(fn, 90, monitor);
            if (!res.decompileCompleted()) {
                failed++;
                doneW.println(addrStr + "\t" + label + "\t0\tfail");
                doneW.flush();
                continue;
            }
            decompiled++;
            PrintWriter w = writers.get(label);
            if (w == null) {
                w = new PrintWriter(new FileWriter(new File(partsDir, label + ".c.part"), true));
                writers.put(label, w);
            }
            long size = fn.getBody().getNumAddresses();
            w.println();
            w.println("/* ================= " + name + " ================= */");
            w.println("/* entry=" + addrStr + " size=" + size + " */");
            w.println(res.getDecompiledFunction().getC());
            w.flush();
            doneW.println(addrStr + "\t" + label + "\t" + size + "\tok");
            doneW.flush();

            if (n % 200 == 0) {
                long dt = (System.currentTimeMillis() - t0) / 1000;
                println("progress " + n + " ok=" + decompiled + " fail=" + failed + " " + dt + "s");
            }
        }

        for (PrintWriter w : writers.values()) {
            w.close();
        }
        doneW.close();
        println("DONE processed=" + n + " decompiled=" + decompiled + " failed=" + failed
            + " elapsed=" + ((System.currentTimeMillis() - t0) / 1000) + "s");
    }
}
