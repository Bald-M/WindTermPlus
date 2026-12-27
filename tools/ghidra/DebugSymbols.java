import ghidra.app.script.GhidraScript;
import ghidra.program.model.symbol.*;

public class DebugSymbols extends GhidraScript {
    @Override
    public void run() throws Exception {
        String needle = getScriptArgs()[0];
        int n = 0;
        SymbolIterator it = currentProgram.getSymbolTable().getAllSymbols(true);
        while (it.hasNext()) {
            Symbol s = it.next();
            String raw = s.getName();
            String stripped = raw.replaceAll("[0-9]+", "");
            if (raw.contains(needle) || stripped.contains(needle)) {
                println(s.getSymbolType() + " | " + s.getAddress() + " | " + raw);
                n++;
            }
        }
        println("hits=" + n);
    }
}
