import io
import json
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "adapters"))
import adapter_common


class AdapterProtocolTests(unittest.TestCase):
    def test_multiple_records_one_process(self):
        source = '{"id":"a"}\\n{"id":"b"}\\n'
        output = io.StringIO()
        with patch.object(sys, "stdin", io.StringIO(source)), patch.object(sys, "stdout", output):
            adapter_common.serve(lambda row: {"prediction": row["id"]})
        rows = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(rows, [{"prediction": "a"}, {"prediction": "b"}])


if __name__ == "__main__":
    unittest.main()
