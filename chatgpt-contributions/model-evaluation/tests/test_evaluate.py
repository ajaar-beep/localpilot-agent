import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import evaluate


class EvaluationTests(unittest.TestCase):
    def test_exact_and_token_f1(self):
        self.assertEqual(evaluate.exact_match(" A  B ", "a b"), 1.0)
        self.assertAlmostEqual(evaluate.token_f1("a b", "b c"), 0.5)

    def test_macro_f1(self):
        self.assertAlmostEqual(evaluate.macro_f1(["a", "a", "b"], ["a", "b", "b"]), 2/3)

    def test_retrieval(self):
        self.assertEqual(evaluate.retrieval([{"ranking": ["x", "y"], "relevant": ["y"]}], 2), (1.0, 0.5))

    def test_spearman(self):
        self.assertAlmostEqual(evaluate.spearman([1, 1, 2], [3, 3, 4]), 1.0)

    def test_error_rates(self):
        self.assertAlmostEqual(evaluate.error_rate("hello world", "hello word", "word"), 0.5)
        self.assertGreater(evaluate.error_rate("cat", "cut", "char"), 0)

    def test_rouge_l(self):
        self.assertAlmostEqual(evaluate.rouge_l("a b c", "a c"), 0.8)


if __name__ == "__main__":
    unittest.main()
