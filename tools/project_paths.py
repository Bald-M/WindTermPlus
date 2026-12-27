"""Default local analysis paths, independent of the caller's working directory."""
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[1] / 'workspace'
SYMBOLS = WORKSPACE / 'symbols'
META = WORKSPACE / 'meta'
SYMBOL_TABLE = META / 'symbols_addr.tsv'
INVENTORY = SYMBOLS / 'symbols_unique.txt.inventory.json'
TARGETS = WORKSPACE / 'targets'
PARTS_RUN = WORKSPACE / 'decompiled_run'
DECOMPILED = WORKSPACE / 'decompiled'
COVERAGE = WORKSPACE / 'coverage.tsv'
