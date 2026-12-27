"""Exercise the command-line tools without reading the user's local analysis data."""
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class WorkspaceTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name) / 'project with spaces'
        self.tools = self.root / 'tools'
        self.tools.mkdir(parents=True)
        for script in (ROOT / 'tools').glob('*.py'):
            shutil.copyfile(script, self.tools / script.name)
        self.workspace = self.root / 'workspace'

    def run_tool(self, script, *args, success=True):
        # Deliberately run outside the repository to detect cwd-dependent paths.
        result = subprocess.run(
            [sys.executable, '-B', self.tools / script, *args],
            cwd=self.root.parent, text=True, capture_output=True,
        )
        if success:
            self.assertEqual(result.returncode, 0, result.stderr)
            return result.stdout
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('Traceback', result.stderr)
        return result.stderr

    def test_query_on_fresh_clone_explains_missing_data(self):
        error = self.run_tool('show_fn.py', '-l', 'Demo::', success=False)
        self.assertIn('workspace/decompiled', error)
        self.assertFalse(self.workspace.exists())

    @unittest.skipUnless(shutil.which('c++filt'), 'requires c++filt')
    def test_generated_files_stay_in_workspace(self):
        symbols = self.workspace / 'symbols'
        symbols.mkdir(parents=True)
        (symbols / 'nm_posix.txt').write_text('0000000000001000 T Demo::hello()\n')
        names = symbols / 'symbols_unique.txt'
        names.write_text('Demo::hello()\n')
        self.run_tool('inventory.py', names)
        self.run_tool('build_symbol_table.py')
        self.run_tool('build_targets.py')
        targets = self.workspace / 'targets'
        self.assertEqual((targets / 'decompile_targets.tsv').read_text(),
                         '1000\tDemo\tDemo::hello()\n')
        self.assertIn('targets: 1', (targets / 'targets_summary.txt').read_text())

        parts = self.workspace / 'decompiled_run' / '_parts'
        parts.mkdir(parents=True)
        (parts / 'Demo.c.part').write_text(
            '/* ===== Demo::hello() ===== */\n/* entry=1000 size=1 */\nvoid hello() {}\n'
        )
        self.run_tool('beautify.py')
        self.run_tool('class_index.py')
        self.run_tool('coverage.py')
        index = self.workspace / 'decompiled' / '_index.md'
        self.assertIn('Demo.c', index.read_text(encoding='utf-8'))
        self.assertIn('1\t1\tDemo\tDemo.c', (self.workspace / 'coverage.tsv').read_text())
        self.assertIn('void hello()', self.run_tool('show_fn.py', 'Demo::hello'))
        self.assertEqual(set(self.root.iterdir()), {self.tools, self.workspace})
        self.assertFalse(list(self.tools.glob('*.tsv')))

    def test_terminal_rules_use_local_pseudocode(self):
        dec = self.workspace / 'decompiled'
        dec.mkdir(parents=True)
        (dec / 'SuperTerm.c').write_text('/* ===== SuperTerm::read() ===== */\n')
        (dec / 'SuperCommander.c').write_text('/* ===== SuperCommander::move() ===== */\n')
        term = self.workspace / 'sample.term'
        term.write_text('{"input":{"match":"(?<Read>a)(?<Move>b)"}}')
        self.assertIn('2/2', self.run_tool('term_groups.py', term))

    def test_git_ignores_local_data_but_keeps_sources(self):
        if (ROOT / '.gitignore').is_file():
            shutil.copyfile(ROOT / '.gitignore', self.root / '.gitignore')
        subprocess.run(['git', 'init', '-q'], cwd=self.root, check=True)
        local = ['workspace/engine', 'workspace/decompiled/Demo.c', 'workspace/ghidra_project/WT.gpr',
                 'src/libssh/tests/keys/id_rsa', 'tools/__pycache__/demo.pyc', '.env', '.DS_Store']
        sources = ['src/Demo.c', 'tools/coverage.py', 'docs/analysis.md', 'tests/sample.json']
        result = subprocess.run(
            ['git', 'check-ignore', '--no-index', '--stdin'], cwd=self.root,
            input='\n'.join(local + sources) + '\n', text=True, capture_output=True,
        )
        self.assertEqual(set(result.stdout.splitlines()), set(local), result.stderr)
