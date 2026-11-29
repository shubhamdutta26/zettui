"""Headless regression checks for the optional graph cache; no GTK needed."""
import json
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

CACHE = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src/graph/web/window.py"))


class LayoutCacheTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        env = patch.dict(os.environ, {"XDG_CACHE_HOME": self.directory.name})
        env.start()
        self.addCleanup(env.stop)
        self.path = CACHE["cache_path"]()

    def test_round_trip_and_mismatched_topology(self):
        coords = [[1, 2], [-3.5, 0]]
        CACHE["store_layout"]("first", 2, coords)
        self.assertEqual(CACHE["load_layout"]("first", 2), coords)
        self.assertIsNone(CACHE["load_layout"]("second", 2))
        self.assertIsNone(CACHE["load_layout"]("first", 1))
        self.assertEqual(self.path.stat().st_mode & 0o777, 0o600)
        self.assertEqual(set(json.loads(self.path.read_text())), {"key", "positions"})

    def test_corrupt_oversized_and_invalid_cache(self):
        self.path.parent.mkdir()
        for raw in ("{", "[]", '{"key":"first","positions":[[NaN,0]]}', " " * (CACHE["CACHE_LIMIT"] + 1)):
            self.path.write_text(raw)
            self.assertIsNone(CACHE["load_layout"]("first", 1))
        for coords in ([[True, 0]], [[1e8, 0]], [[float("inf"), 0]], [[0]], [[0, 0], [1, 1]]):
            self.assertFalse(CACHE["valid_positions"](coords, 1))

    def test_unwritable_cache_is_optional(self):
        self.path.parent.write_text("not a directory")
        CACHE["store_layout"]("first", 1, [[0, 0]])
        self.assertIsNone(CACHE["load_layout"]("first", 1))

    def test_unresolvable_home_is_optional(self):
        with patch.dict(os.environ, {"XDG_CACHE_HOME": ""}), patch.object(
            Path, "home", side_effect=RuntimeError("no home")
        ):
            CACHE["store_layout"]("first", 1, [[0, 0]])
            self.assertIsNone(CACHE["load_layout"]("first", 1))

    def test_signature_tracks_topology_not_titles(self):
        def signature(paths, edges, title="Title"):
            payload = {"nodes": [{"path": p, "title": title} for p in paths], "edges": edges}
            return CACHE["graph_signature"]('<script id="payload" type="application/json">' + json.dumps(payload) + '</script>')
        key, count = signature(["a.md", "b.md"], [[0, 1]])
        self.assertEqual(count, 2)
        self.assertEqual(key, signature(["a.md", "b.md"], [[0, 1]], "Changed")[0])
        self.assertNotEqual(key, signature(["a.md", "c.md"], [[0, 1]])[0])
        self.assertNotEqual(key, signature(["a.md", "b.md"], [])[0])


if __name__ == "__main__":
    unittest.main()
