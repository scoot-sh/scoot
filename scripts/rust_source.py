"""Reading Rust source as text, for the check scripts beside this file.

Not a parser: just enough to tell code from comments, strings and character
literals, so a check cannot mistake one for the other. Stdlib only; tests in
scripts/test_rust_source.py.
"""
import re

# The start of a block comment (they nest, so mask_rust finds the end), a
# line comment, or a string or character literal. A lifetime is none of
# them: no quote follows its first character. Every alternative starts with
# a fixed character, which makes the search several times faster; so the `b`
# or `c` of a `b"..."` or `cr"..."` stays, which hides nothing.
_NOT_CODE = re.compile(
    r"/\*|//[^\n]*"
    r'|r(#*)".*?"\1|"[^"\\]*(?:\\.[^"\\]*)*"'
    r"|'(?:\\.[^'\n]*|[^'\\\n])'",
    re.DOTALL,
)


def blank(text):
    """text with every character but its newlines turned to a space."""
    if "\n" not in text:
        return " " * len(text)
    return "\n".join([" " * len(line) for line in text.split("\n")])


def matching_end(text, pos, opening, closing):
    """Where the bracket opened just before pos closes, nested pairs
    included; the end of the text if it never does."""
    depth = 1
    for m in re.compile(f"{re.escape(opening)}|{re.escape(closing)}").finditer(text, pos):
        depth += 1 if m.group() == opening else -1
        if not depth:
            return m.end()
    return len(text)


def mask_rust(text, literals=True):
    """Rust source with its comments, and its string and character literals
    unless `literals` is False, turned to spaces. Every offset and line
    number stays."""
    out, pos = [], 0
    while m := _NOT_CODE.search(text, pos):
        start, end = m.span()
        comment = text[start] == "/"
        if m.group() == "/*":
            end = matching_end(text, end, "/*", "*/")
        out.append(text[pos:start])
        out.append(blank(text[start:end]) if comment or literals else text[start:end])
        pos = end
    out.append(text[pos:])
    return "".join(out)
