import io
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory

from check import findings_for_text, main


class TokioTestCheck(unittest.TestCase):
    def test_plain(self):
        text = '#[tokio::test]\nasync fn plain() -> Result<()> { Ok(()) }\n'
        findings = findings_for_text(text)
        self.assertEqual(len(findings), 1)
        self.assertEqual(findings[0].name, 'plain')
        self.assertEqual(findings[0].line, 1)

    def test_start_paused(self):
        text = '#[tokio::test(start_paused = true)]\nasync fn paused() -> Result<()> { Ok(()) }\n'
        self.assertEqual(len(findings_for_text(text)), 1)

    def test_multi_thread(self):
        text = '#[tokio::test(flavor = "multi_thread", worker_threads = 2)]\nasync fn threaded() -> Result<()> { Ok(()) }\n'
        self.assertEqual(len(findings_for_text(text)), 1)

    def test_current_thread(self):
        text = '#[tokio::test(flavor = "current_thread")]\nasync fn current() -> Result<()> { Ok(()) }\n'
        self.assertEqual(len(findings_for_text(text)), 1)

    def test_multi_line_signature(self):
        text = '#[tokio::test]\nasync fn multi(\n    x: u32,\n) ->\n    Result<()>\n{\n    Ok(())\n}\n'
        findings = findings_for_text(text)
        self.assertEqual(len(findings), 1)
        self.assertEqual(findings[0].name, 'multi')

    def test_unit_return_not_flagged(self):
        text = '#[tokio::test]\nasync fn unit() { }\n#[tokio::test]\nasync fn unit_arrow() -> () { }\n'
        self.assertEqual(findings_for_text(text), [])

    def test_string_literal_not_flagged(self):
        text = 'let s = "#[tokio::test]\\nasync fn fake() -> Result<()> { Ok(()) }";\n'
        self.assertEqual(findings_for_text(text), [])
        text = 'let s = r#"#[tokio::test]\nasync fn fake() -> Result<()> { Ok(()) }"#;\n'
        self.assertEqual(findings_for_text(text), [])

    def test_pub_async_fn_flagged(self):
        text = '#[tokio::test]\npub async fn pubbed() -> Result<()> { Ok(()) }\n'
        self.assertEqual(len(findings_for_text(text)), 1)

    def test_sync_fn_not_flagged(self):
        text = '#[tokio::test]\nfn sync() -> Result<()> { Ok(()) }\n'
        self.assertEqual(findings_for_text(text), [])

    def test_main_reports_file_line_and_total(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'a.rs').write_text('#[tokio::test]\nasync fn one() -> Result<()> { Ok(()) }\n')
            (root / 'b.rs').write_text('#[tokio::test]\nasync fn unit() { }\n')
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertEqual(main(['--root', str(root)]), 1)
            lines = out.getvalue().splitlines()
            self.assertIn(f'{root}/a.rs:1: tokio_test_non_unit_return: async fn one -> Result<()>', lines)
            self.assertEqual(lines[-1], 'total: 1 findings')
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'a.rs').write_text('#[tokio::test]\nasync fn unit() { }\n')
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertEqual(main(['--root', str(root)]), 0)
            self.assertEqual(out.getvalue().splitlines()[-1], 'total: 0 findings')


if __name__ == '__main__':
    unittest.main()
