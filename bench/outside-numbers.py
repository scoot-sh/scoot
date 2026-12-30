#!/usr/bin/env python3
"""Finds arithmetic that a number from outside could make trap.

    bench/outside-numbers.py            what has no mark, and exit 1 if there is any
    bench/outside-numbers.py --all      also what is marked or plainly right, and why
    bench/outside-numbers.py FILE...    only these files

A trap ends the session, and Blood traps on +, - and * that do not fit, on a
shift by the width or more, on a division by zero and on a place that is not
there. Conversions of whole numbers never trap: they cut. So what is asked is:

narrow   + - * in fewer than 64 bits. Everything a client says fits in 32, so
         two of its numbers may not: make them wide first, then add.
less     a - b without a sign, where bytes from outside are read (READERS).
shift    << or >> by what is not written there.
divide   / or % by what is not written there.
place    [x] or an allocation by a number as it came, which nothing compares.
rows     a loop over the rows of a part that may be empty one way only: it has
         rows, and each is less than nothing wide.

What was looked at and holds is marked, with why. A mark stands on the line, or
right above it, or above the function: then it is for all that is in there, so
whoever adds to such a function reads it again. One that is for nothing is told.

    // Bounded: a table has 65,536 objects at most.

It reads types as they are written and follows names through a function. Where it
cannot tell a type it says nothing, so it misses some: how many was measured
against the compiler's own list, see "Numbers from clients" in ARCHITECTURE.md.
"""

import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent / "src"
LOOKED_AT = ("scoot", "scoot-xwm", "scoot-dbus", "scoot-gl", "scoot-cursor")
KNOWN = LOOKED_AT + ("scoot-core", "scoot-ipc", "scoot-look", "scoot-common", "scootkit")
# Not part of a session: made by a script, or a client of its own.
LEFT_OUT = re.compile(r"_tests\.blood$|/protocol/|/record/|/toy\.blood$|/package\.blood$|/help\.blood$")
READERS = {
    "scoot/wire.blood", "scoot/server.blood", "scoot/sys.blood", "scoot/drm.blood", "scoot/drm_planes.blood",
    "scoot/planes.blood", "scoot/dmabuf.blood", "scoot/xserver.blood", "scoot/chart.blood",
    "scoot-xwm/wire.blood", "scoot-xwm/wm.blood", "scoot-xwm/facts.blood", "scoot-xwm/pick.blood", "scoot-xwm/dnd.blood",
    "scoot-dbus/reader.blood", "scoot-dbus/conn.blood", "scoot-dbus/message.blood", "scoot-dbus/sys.blood",
    "scoot-dbus/address.blood", "scoot-dbus/link.blood", "scoot-cursor/xcursor.blood",
}
NARROW = {"i8", "u8", "i16", "u16", "i32", "u32"}
WHOLE = NARROW | {"i64", "u64"}
TOKEN = re.compile(r"[A-Za-z_][\w#]*|\d[\w]*(?:\.\d[\w]*)?|<<=|>>=|\.\.=|<<|>>|->|=>|==|!=|<=|>=|&&|\|\||\?\?|\.\.|[-+*/%]=|.")
# What reads a number that somebody else wrote.
OUTSIDE = re.compile(r"\.(?:uint|int|bits|word|u16|u32|i32|u64|load_[iu]\d+_[lb]e)\(")
MARK = re.compile(r"// Bounded: (.*)")
ALLOCATES = {"with_capacity", "zeroed", "filled", "resize", "reserve"}
# What the source itself says: a number, or a constant.
WRITTEN = re.compile(r"\d\w*|(?:[\w#]+\.)*[A-Z][A-Z_0-9]*")
WORDS = {"if", "else", "return", "in", "match", "let", "while", "for", "fail", "is", "continue", "break", "mut", "move", "catch", "try", "loop", "assert"}


def blank(text):
    """The text without what strings and comments say; as long as before."""
    def gone(m):
        return re.sub(r"[^\n]", " ", m[0]) if m[0].startswith("//") else '"' + re.sub(r"[^\n]", " ", m[0][1:-1]) + '"'
    return re.sub(r'"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"|//[^\n]*|b?\'(?:\\.|[^\'\\])\'', lambda m: "0" if m[0][-1] == "'" else gone(m), text)


def short(kind):
    """A type by its last name: scoot.world.Rect is Rect."""
    kind = re.sub(r"^(view|mut|move)\s+", "", kind.strip())
    return re.sub(r"[\w#]+\.(?=[\w#])", "", kind)


def split(text, by=","):
    out, depth, last = [], 0, 0
    for i, c in enumerate(text):
        if c in "([{<":
            depth += 1
        elif c in ")]}" or c == ">" and text[i - 1] != "-":
            depth -= 1
        elif c == by and depth == 0:
            out.append(text[last:i])
            last = i + 1
    out.append(text[last:])
    return [x for x in (p.strip() for p in out) if x]


def closing(text, i):
    pair = {"(": ")", "[": "]", "{": "}", "<": ">"}[text[i]]
    depth = 0
    for k in range(i, len(text)):
        if text[k] == text[i]:
            depth += 1
        elif text[k] == pair and not (pair == ">" and text[k - 1] == "-"):
            depth -= 1
            if depth == 0:
                return k
    return len(text) - 1


def element(kind):
    """What a list, slice or option of that type holds."""
    m = re.fullmatch(r"(?:Vec|Option|Box)<(.*)>", kind)
    if m:
        return short(m[1])
    if kind.startswith("["):
        return short(split(kind[1:-1], ";")[0])
    return ""


class Types:
    def __init__(self):
        self.fields, self.variants, self.returns, self.consts = {}, {}, {}, {}
        self.loose_fields, self.loose_returns, self.spaced = {}, {}, {}

    def read(self, text):
        space = re.search(r"^namespace ([\w#.]+)", text, re.M)
        space = space[1] if space else ""
        for m in re.finditer(r"\bstruct ([\w#]+)(?:<[^>{]*>)?\s*\{", text):
            body = text[m.end():closing(text, m.end() - 1)]
            self.fields.setdefault(m[1], {}).update(self.members(body))
        for m in re.finditer(r"\benum ([\w#]+)(?:<[^>{]*>)?\s*\{", text):
            body = text[m.end():closing(text, m.end() - 1)]
            for v in re.finditer(r"([A-Z]\w*)\s*([({])", body):
                inner = body[v.end():closing(body, v.end() - 1)]
                got = self.members(inner) if v[2] == "{" else {str(i): short(p) for i, p in enumerate(split(inner))}
                self.variants.setdefault(v[1], []).append(got)
        for m in re.finditer(r"\bfn ([\w#.]+)(?:<[^>(]*>)?\(", text):
            rest = text[closing(text, m.end() - 1) + 1:][:200]
            back = re.match(r"\s*->\s*(\([^)]*\)|\[[^\]]*\]|[\w#.]+(?:<[^{]*?>)?)(?=\s|\{|$)", rest)
            kind = short(back[1]) if back else ""
            self.spaced[space, m[1]] = kind
            self.returns[m[1]] = kind if self.returns.get(m[1], kind) == kind else ""
            self.loose_returns.setdefault(m[1].split(".")[-1], set()).add(kind)
        for m in re.finditer(r"\bconst (\w+): ([^=\n]+)=", text):
            self.consts[m[1]] = short(m[2])

    def members(self, body):
        out = {}
        for part in re.split(r"\n", body):
            for one in split(part):
                m = re.match(r"(?:pub |priv )?([\w#]+)\s*:\s*([^=]+)", one)
                if m:
                    out[m[1]] = short(m[2])
                    self.loose_fields.setdefault(m[1], set()).add(out[m[1]])
        return out

    def field(self, of, name):
        if of in self.fields:
            return self.fields[of].get(name, "")
        if of:
            return ""
        all = self.loose_fields.get(name, set())
        return next(iter(all)) if len(all) == 1 else ""


class Reader:
    """One function: what its names are, and its operators."""

    def __init__(self, types, tokens, names, outer, space):
        self.types, self.t, self.names, self.outer, self.space = types, tokens, names, outer, space
        self.counted = set()
        self.pair = {}
        stack = []
        for i, (x, _) in enumerate(tokens):
            if x in ("(", "[", "{"):
                stack.append(i)
            elif x in (")", "]", "}") and stack:
                j = stack.pop()
                self.pair[i], self.pair[j] = j, i

    def text(self, i):
        return self.t[i][0] if 0 <= i < len(self.t) else ""

    def chain(self, i):
        """The type of the operand that starts at i, and where it ends."""
        while self.text(i) in ("-", "~", "!", "mut", "move"):
            i += 1
        x, kind, path = self.text(i), "", ""
        if x == "(":
            end = self.pair.get(i, i)
            kind = self.inside(i + 1, end)
            i = end + 1
        elif re.match(r"\d", x):
            m = re.search(r"(?<![xX\da-fA-F_])([iuf]\d+)$|([iu](?:8|16|32|64))$", x)
            kind = (m[1] or m[2]) if m and not x.startswith("0x") else "f64" if "." in x else "number"
            i += 1
        elif re.match(r"[A-Za-z_]", x) and x not in WORDS:
            path, i = x, i + 1
            kind = self.names.get(x) or self.types.consts.get(x, "")
            if self.text(i) == "(":
                kind = self.types.spaced.get((self.space, x)) or self.types.returns.get(x) or self.types.returns.get(self.outer + "." + x, "")
                i = self.pair.get(i, i) + 1
        else:
            return "", i
        while True:
            x = self.text(i)
            if x == "." and re.match(r"[\w#]", self.text(i + 1)):
                name = self.text(i + 1)
                i += 2
                if self.text(i) == "(":
                    kind = self.call(kind, path, name, i)
                    i = self.pair.get(i, i) + 1
                elif name.isdigit() and kind.startswith("("):
                    parts = split(kind[1:-1])
                    kind = parts[int(name)] if int(name) < len(parts) else ""
                elif path and path not in self.names and re.fullmatch(r"[A-Z][A-Z_0-9]*", name):
                    kind = self.types.consts.get(name, "")
                else:
                    kind = self.types.field(kind, name)
                path = path + "." + name if path else ""
            elif x == "[":
                end = self.pair.get(i, i)
                cut = any(self.text(k) == ".." for k in range(i + 1, end))
                kind, i, path = kind if cut else element(kind), end + 1, ""
            elif x == "?" and self.text(i + 1) != "?":
                i += 1
            else:
                return kind, i

    def call(self, of, path, name, i):
        m = re.fullmatch(r"to_([iuf]\d+)", name)
        if m:
            return m[1]
        if name in ("len", "count", "popcount_wide"):
            return "u64"
        if name in ("abs", "clone", "saturating_add", "saturating_sub", "saturating_mul", "wrapping_add", "popcount", "trailing_zeros"):
            return of
        if name in ("min", "max", "clamp") and path.endswith("num"):
            for part in range(i + 1, self.pair.get(i, i)):
                if self.text(part - 1) in ("(", ","):
                    kind = self.chain(part)[0]
                    if kind in WHOLE:
                        return kind
            return ""
        if name in ("load_u32_le", "load_u32_be"):
            return "u32"
        if name in ("load_u64_le", "load_u64_be"):
            return "u64"
        if name in ("view_of", "view_range"):
            return "[" + (element(of) or "u8") + "]"
        if of + "." + name in self.types.returns:
            return self.types.returns[of + "." + name]
        if path and path.split(".")[-1] + "." + name in self.types.returns:
            return self.types.returns[path.split(".")[-1] + "." + name]
        if name in self.types.returns and path not in self.names:
            return self.types.returns[name]
        if of in WHOLE or of.startswith("f"):
            return of
        all = self.types.loose_returns.get(name, set())
        return next(iter(all)) if len(all) == 1 and not of else ""

    def inside(self, a, b):
        """What an expression between two places is: a tuple, or its first
        operand that says so."""
        parts, last, k = [], a, a
        while k < b:
            if self.text(k) in ("(", "[", "{"):
                k = self.pair.get(k, k)
            elif self.text(k) == ",":
                parts.append((last, k))
                last = k + 1
            k += 1
        if parts:
            return "(" + ", ".join(self.value(x, y) or "?" for x, y in parts + [(last, b)]) + ")"
        return self.value(a, b)

    def value(self, a, b):
        k, first = a, ""
        if self.text(a) == "if":
            k = a
            while k < b and self.text(k) != "{":
                k = self.pair.get(k, k) + 1 if self.text(k) in ("(", "[") else k + 1
            return self.value(k + 1, self.pair.get(k, k))
        while k < b:
            kind, end = self.chain(k)
            if self.text(end) in ("==", "!=", "<", ">", "<=", ">=", "is", "&&", "||"):
                return "bool"
            if kind and kind != "number":
                first = first or kind
            elif kind == "number" and not first:
                first = ""
            if self.text(end) in ("+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "??") and end > k:
                k = end + (2 if self.text(end) == "?" else 1)
                continue
            break
        return first

    def said(self, a, b):
        return re.sub(r" ?([.()\[\]]) ?", r"\1", " ".join(self.text(k) for k in range(a, b)))

    def is_small(self, said):
        """Made only of what is written in the source and of loops over it, or
        a few bits of something."""
        if re.fullmatch(r"\(.*& (?:0x[0-9a-fA-F]{1,4}|\d{1,5})\)(?:\.to_[iu]\d+\(\))?", said):
            return True
        return all(x in self.counted or WRITTEN.fullmatch(x) or x.startswith("to_") for x in re.findall(r"(?:[a-z_]\w*\.)*[A-Za-z_]\w*|\d\w*", said))

    def back(self, i):
        """Where the operand that ends at i starts."""
        while i >= 0:
            if self.text(i) in (")", "]", "}"):
                i = self.pair.get(i, i)
                before = self.text(i - 1)
                if self.text(i) != "{" and (re.match(r"[\w#]", before) and before not in WORDS or before in (")", "]")):
                    i -= 1
                    continue
                return i
            if self.text(i) == "?" and self.text(i - 1) != "?":
                i -= 1
                continue
            if re.match(r"[\w#]", self.text(i)) and self.text(i - 1) == "." and self.text(i - 2) != ".":
                if re.match(r"[\w#)\]?]", self.text(i - 2)) and self.text(i - 2) not in WORDS:
                    i -= 2
                    continue
                return i - 1
            return i
        return 0

    def bind(self, names, kind):
        """Names of a pattern, by the type of what it is matched with."""
        if len(names) == 1:
            self.names[names[0]] = kind
        elif kind.startswith("("):
            for name, one in zip(names, split(kind[1:-1])):
                self.names[name] = "" if one == "?" else one

    def learn(self):
        t, n = self.text, len(self.t)
        for i in range(n):
            if t(i) == "let":
                k = i + 1
                names = []
                if t(k) == "(":
                    end = self.pair.get(k, k)
                    names = [t(j) for j in range(k + 1, end) if re.match(r"[a-z_]", t(j))]
                    k = end + 1
                elif re.match(r"[a-z_]", t(k)):
                    names, k = [t(k)], k + 1
                if not names:
                    continue
                if t(k) == ":":
                    j, said = k + 1, ""
                    while j < n and t(j) != "=":
                        said += t(j) + (" " if t(j) == "view" else "")
                        j += 1
                    self.bind(names, short(said))
                elif t(k) == "=":
                    end = k + 1
                    while end < n and self.t[end][1] == self.t[k][1] and t(end) not in (";", "catch"):
                        end = self.pair.get(end, end) + 1 if t(end) in ("(", "[", "{") else end + 1
                    self.bind(names, self.inside(k + 2, end - 1) if t(k + 1) == "(" and self.pair.get(k + 1) == end - 1 else self.value(k + 1, end))
            elif t(i) == "for" and re.match(r"[a-z_]", t(i + 1)) and t(i + 2) == "in":
                kind, end = self.chain(i + 3)
                if t(end) in ("..", "..="):
                    other, stop = self.chain(end + 1)
                    if WRITTEN.fullmatch(self.said(i + 3, end)) and WRITTEN.fullmatch(self.said(end + 1, stop)):
                        self.counted.add(t(i + 1))
                    self.names[t(i + 1)] = kind if kind not in ("", "number") else other if other != "number" else ""
                else:
                    self.names[t(i + 1)] = element(kind)
            elif t(i) == "." and re.match(r"[A-Z]", t(i + 1)) and t(i + 2) in ("{", "("):
                end = self.pair.get(i + 2, i + 2)
                after = t(end + 1)
                asked = t(i - 1) == "is"
                if not asked and after not in ("=>", "|") or t(i + 1) == "Some" and not asked:
                    continue
                if t(i + 1) == "Some":
                    self.bind([t(j) for j in range(i + 3, end) if re.match(r"[a-z_]", t(j))], element(self.chain(self.back(i - 2))[0]))
                    continue
                wants = [v for v in self.types.variants.get(t(i + 1), [])]
                j = i + 3
                place = 0
                while j < end:
                    name = t(j)
                    if re.match(r"[a-z_]", name):
                        new = t(j + 2) if t(j + 1) == ":" else name
                        kinds = {v[k] for v in wants for k in (name, str(place)) if k in v}
                        if len(kinds) == 1:
                            self.names[new] = kinds.pop()
                        j += 2 if new != name else 0
                    elif name == ",":
                        place += 1
                    j += 1


def asked(one, two, whole):
    """Whether the function compares the two somewhere. Not a proof: a sign that
    somebody thought of it, and where to look."""
    a, b = re.escape(one), re.escape(two)
    order = r"(?:[<>]=?|==|!=)"
    ends = r"(?![\w.(\[])"
    if re.search(rf"(?<![\w.]){a} {order} {b}{ends}|(?<![\w.]){b} {order} {a}{ends}", whole):
        return True
    if re.fullmatch(r"\d+", two):
        held = re.escape(re.sub(r"\.len\(\)$", "", one))
        return bool(re.search(rf"(?<![\w.]){a} {order} \d+|{held}\.(?:is_empty|push)\(", whole))
    return False


def functions(text):
    """Name, first line and text of each, by how the formatter lays them out."""
    space, lines = "", text.split("\n")
    i = 0
    while i < len(lines):
        m = re.match(r"namespace ([\w#.]+)", lines[i])
        if m:
            space = m[1]
        m = re.match(r"((?:@[^\n]*?\)\s*)?)(?:pub |priv )?fn ([\w#.]+)", lines[i])
        if m:
            j = i
            if not (lines[i].rstrip().endswith("}") and lines[i].count("{") == lines[i].count("}")):
                while j + 1 < len(lines) and lines[j] != "}":
                    j += 1
            wraps = "@overflow(wrap)" in "".join(lines[max(i - 3, 0):i + 1])
            yield m[2], i, "\n".join(lines[i:j + 1]), wraps, space
            i = j
        i += 1


def raw(r, whole):
    """Names that hold a number as it came, which nothing here compared."""
    t, n, out = r.text, len(r.t), set()
    asks = any(k.endswith("Request") for k in r.names.values())
    for i in range(n):
        if asks and t(i) == "." and re.match(r"[A-Z]", t(i + 1)) and t(i + 2) == "{" and t(r.pair.get(i + 2, i) + 1) in ("=>", "|"):
            out |= {t(j) for j in range(i + 3, r.pair[i + 2]) if r.names.get(t(j)) in WHOLE}
        elif t(i) == "let" and re.match(r"[a-z_]", t(i + 1)) and t(i + 2) == "=":
            end = i + 3
            while end < n and r.t[end][1] == r.t[i][1]:
                end += 1
            what = r.said(i + 3, end)
            if re.search(r"\b(?:min|clamp)\(", what):
                continue
            if OUTSIDE.search(what) or any(re.search(rf"(?<![\w.]){x}(?![\w(])", what) for x in out) and r.names.get(t(i + 1)) in WHOLE:
                out.add(t(i + 1))
    return {x for x in out if not re.search(rf"(?<![\w.]){x}(?:\.to_\w+\(\))? (?:[<>]=?|==) |(?:[<>]=?|==) {x}(?![\w.(])", whole)}


def look(path, name, start, text, wraps, types, space=""):
    """Each thing that could trap: line, rule, what it is, why it is fine."""
    head = text.index("(")
    close = closing(text, head)
    names = {}
    for p in split(text[head + 1:close]):
        m = re.match(r"(?:mut |move )?([\w#]+)\s*:\s*(.+)", re.sub(r"\s+", " ", p))
        if m:
            names[m[1]] = short(m[2])
    body = text[close + 1:]
    line = start + text[:close + 1].count("\n") + 1
    tokens = []
    for row in body.split("\n"):
        tokens += [(x, line) for x in TOKEN.findall(row) if not x.isspace()]
        line += 1
    r = Reader(types, tokens, names, name.rsplit(".", 1)[0], space)
    r.learn()
    t = r.text
    whole, said = r.said(0, len(tokens)), r.said
    out = []
    came = raw(r, whole)

    for i, (x, at) in enumerate(tokens):
        if came and x in ("[", "(") and (re.match(r"[\w)\]]", t(i - 1)) and t(i - 1) not in WORDS if x == "[" else t(i - 1) in ALLOCATES):
            inside = said(i + 1, r.pair.get(i, i))
            used = [k for k in came if re.search(rf"(?<![\w.]){k}(?![\w(])", inside) and not re.search(rf"\w\([^)]*\b{k}\b", inside)]
            if used:
                out.append((at, "place", said(r.back(i - 1), r.pair.get(i, i) + 1), ""))
        if x in ("+", "-", "*", "/", "%", "<<", ">>") or x in ("+=", "-=", "*=", "/=", "%=", "<<=", ">>="):
            before = t(i - 1)
            if not (re.match(r"[\w#)\]}?]", before) and before not in WORDS) or before == "}":
                continue
            a = r.back(i - 1)
            left = r.chain(a)[0]
            right, end = r.chain(i + 1)
            op = x.rstrip("=")
            while op in ("<<", ">>") and t(end) in ("*", "+", "-", "/"):
                end = r.chain(end + 1)[1]
            what = said(a, i) + " " + x + " " + said(i + 1, end)
            one, two = said(a, i), said(i + 1, end)
            fixed = r.is_small(two)
            kind = left if left in WHOLE else right if op not in ("<<", ">>") else left
            if op in ("/", "%"):
                if kind in WHOLE and not fixed:
                    out.append((at, "divide", what, "at least one" if re.search(r"max\(.*, [1-9]\d*\)|^\(.* \+ 1\)$", two) else ""))
            elif op in ("<<", ">>"):
                if kind in WHOLE and not fixed:
                    out.append((at, "shift", what, ""))
            elif kind in NARROW:
                why = "wraps on purpose" if wraps else "written out" if fixed and r.is_small(one) else "a count" if x in ("+=", "-=") and two == "1" else ""
                if not why and (op == "-" and asked(one, two, whole) or two == "1" and f"{one} == std.{kind}.MAX" in whole):
                    why = "asked before"
                out.append((at, "narrow", what, why))
            elif kind == "u64" and op == "-" and path in READERS:
                out.append((at, "less", what, "wraps on purpose" if wraps else "written out" if fixed and r.is_small(one) else "asked before" if asked(one, two, whole) else ""))
        elif x == "for" and t(i + 2) == "in":
            m = re.match(r"for \w+ in ([\w.]+?)\.y0(?:\.to_u64\(\))? ?\.\. ?\1\.y1", said(i, i + 40))
            if m:
                out.append((at, "rows", said(i, i + 3) + " " + m[1], "asked before" if m[1] + ".is_empty()" in whole else ""))
    return out


def marked(rows, k):
    """The number of the line with the mark for row k: on it, or among the
    comments and attributes right above; 0 for none."""
    if MARK.search(rows[k]):
        return k + 1
    while k > 0 and re.match(r"\s*(//|@)", rows[k - 1]):
        k -= 1
        if MARK.search(rows[k]):
            return k + 1
    return 0


def main(args):
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", *KNOWN], cwd=HERE, capture_output=True, text=True, check=True).stdout.split()
    files = [f for f in listed if f.endswith(".blood") and not f.endswith("_tests.blood") and (HERE / f).exists()]
    texts = {f: (HERE / f).read_text() for f in files}
    types = Types()
    for f in files:
        types.read(blank(texts[f]))
    wanted = [a for a in args if not a.startswith("--")]
    found = open_ones = idle = 0
    for f in files:
        if not f.startswith(tuple(p + "/" for p in LOOKED_AT)) or LEFT_OUT.search(f) or wanted and f not in wanted:
            continue
        rows, used = texts[f].split("\n"), set()
        for name, start, text, wraps, space in functions(blank(texts[f])):
            for at, rule, what, why in look(f, name, start, text, wraps, types, space):
                if not why:
                    mark = marked(rows, at - 1) or marked(rows, start)
                    if mark:
                        why = MARK.search(rows[mark - 1])[1]
                        used.add(mark)
                found += 1
                open_ones += not why
                if not why or "--all" in args:
                    print(f"{f}:{at}: {rule}: {name}: {what}" + (f"  ({why})" if why else ""))
        for k, row in enumerate(rows, 1):
            if MARK.search(row) and k not in used:
                idle += 1
                print(f"{f}:{k}: idle: nothing under this mark needs it")
    if open_ones:
        print(f"{open_ones} places where a number from outside may end the session, or that need a word why not (see the top of bench/outside-numbers.py)")
    elif not idle:
        print(f"numbers: {found} places looked at, each with a reason")
    return 1 if open_ones or idle else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
