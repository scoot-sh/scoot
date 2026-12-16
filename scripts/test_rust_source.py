#!/usr/bin/env python3
"""Tests for scripts/rust_source.py: what is Rust code and what is not.

Run: python3 scripts/test_rust_source.py
"""
import unittest

import rust_source as rs


class MaskRust(unittest.TestCase):
    # Text that is not code: {name: (the text, whether it is a comment)}.
    NOT_CODE = {
        "line comment": ("// { a }", True),
        "doc comment": ('/// say "{"', True),
        "line comment holding a block's start": ("// /* {", True),
        "block comment": ("/* { */", True),
        "block comment over lines": ("/* {\n * {\n */", True),
        "nested block comment": ("/* a /* b */ { */", True),
        "doubly nested block comment": ("/* /* /* a */ { */ { */", True),
        "nested comment sharing a slash": ("/* /*/ { */ { */", True),
        "block comment opening with a slash": ("/*/ { */", True),
        "block comment holding a quote": ('/* it\'s " { */', True),
        "string": ('"{"', False),
        "string holding comment marks": ('"/* // {"', False),
        "string with an escaped quote": (r'"\" {"', False),
        "string ending in a backslash": (r'"{ \\"', False),
        "string over lines": ('"{\n{"', False),
        "byte string": ('b"{"', False),
        "raw string": ('r"{ \\"', False),
        "raw string with quotes": ('r#"a " { "#', False),
        "raw string with a shorter end inside": ('r##"a "# { "##', False),
        "raw byte string": ('br#"a " {"#', False),
        "raw C string": ('cr#"a " {"#', False),
        "char": ("'{'", False),
        "quote char": ("'\"'", False),
        "escaped quote char": (r"'\''", False),
        "backslash char": (r"'\\'", False),
        "unicode escape": (r"'\u{7b}'", False),
        "byte char": ("b'{'", False),
    }

    def masked(self, text, **kwargs):
        result = rs.mask_rust(text, **kwargs)
        self.assertEqual(len(result), len(text))
        self.assertEqual([i for i, c in enumerate(result) if c == "\n"],
                         [i for i, c in enumerate(text) if c == "\n"])
        return result

    def test_only_code_stays_and_every_offset_with_it(self):
        for name, (text, _comment) in self.NOT_CODE.items():
            with self.subTest(form=name):
                # The `b` of a plain byte literal stays, which hides nothing.
                kept = "b" if text.startswith(('b"', "b'")) else ""
                self.assertEqual(self.masked(f"a = {text}\n; b {{ c }}"),
                                 f"a = {kept}{rs.blank(text[len(kept):])}\n; b {{ c }}")

    def test_literals_stay_when_asked_but_comments_do_not(self):
        for name, (text, comment) in self.NOT_CODE.items():
            with self.subTest(form=name):
                result = self.masked(f"a = {text}\n; b", literals=False)
                self.assertEqual(result, f"a = {rs.blank(text) if comment else text}\n; b")

    def test_a_lifetime_or_a_raw_identifier_is_code(self):
        for text in ("fn f<'a, 'b: 'a>(x: &'a str) -> &'b str { x }", "'outer: loop { break 'outer; }",
                     "let r#type = r#fn;", "for x in y {}", "a / b * c / d"):
            with self.subTest(text=text):
                self.assertEqual(self.masked(text), text)

    def test_a_comment_that_never_closes_runs_to_the_end(self):
        self.assertEqual(self.masked("a /* b /* c */ d\ne"), "a" + " " * 15 + "\n ")

    def test_text_with_nothing_to_mask_is_unchanged(self):
        for text in ("", "\n", "fn a() {}\n"):
            self.assertEqual(self.masked(text), text)


class MatchingEnd(unittest.TestCase):
    def test_nested_pairs_are_skipped(self):
        self.assertEqual(rs.matching_end("{ {} { {} } } }", 1, "{", "}"), 13)

    def test_a_bracket_that_never_closes_ends_with_the_text(self):
        self.assertEqual(rs.matching_end("{ { }", 1, "{", "}"), 5)


if __name__ == "__main__":
    unittest.main()
