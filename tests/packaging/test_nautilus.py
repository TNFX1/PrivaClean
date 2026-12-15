# python3 -m unittest tests/packaging/test_nautilus.py
import importlib.util
import pathlib
import tempfile
import unittest

SRC = pathlib.Path(__file__).resolve().parents[2] / "packaging/linux/nautilus/privaclean.py"
spec = importlib.util.spec_from_file_location("privaclean_menu", SRC)
menu = importlib.util.module_from_spec(spec)
spec.loader.exec_module(menu)


class Filter(unittest.TestCase):
    def test_keeps_supported_files_and_folders(self):
        with tempfile.TemporaryDirectory() as d:
            got = menu.supported([d, "/a/IMG.JPG", "/a/x.webp", "/a/r.pdf", "/a/t.docx", "/a/s.xlsx", "/a/p.pptx", "/a/IMG.HEIC", "/a/v.mp4", "/a/v.MOV"])
            self.assertEqual(got[0], d)
            self.assertEqual(len(got), 10)

    def test_drops_unsupported(self):
        self.assertEqual(menu.supported(["/a/v.webm", "/a/n.txt", "/a/noext", "/a/old.doc"]), [])


if __name__ == "__main__":
    unittest.main()
