import os, re

FRAME = re.compile(r"#\d+ 0x[0-9a-f]+ in (\S+) (\S+?):(\d+)")
ALLOC = re.compile(r"^(x\w*alloc\w*|x\w*dup\w*|xcharalloc|xnrealloc|i\w*alloc\w*|rpl_\w*alloc\w*)$")
FLOAT = re.compile(r"-?(?:(?:N|\d+)(?:\.\d+)?e[+-]?(?:N|\d+)|(?:N|\d+)\.\d+|inf|nan)\b")
CRASH = ("SEGV", "FPE", "ILL", "BUS", "ABRT", "TRAP", "stack-overflow")

EXCLUDED = [("aligned_alloc size", r"invalid alignment requested in aligned_alloc"),
            ("excessive allocation size", r"^requested allocation size"),
            ("reallocarray size overflow", r"^reallocarray parameters overflow"),
            ("zero offset to NULL", r"^applying zero offset to null pointer"),
            ("nonzero offset to NULL", r"^applying non-zero offset"),
            ("null pointer for a nonnull argument", r"^null pointer passed as argument")]

CATEGORY = [("Buffer overflow", r"buffer-overflow|buffer-underflow|negative-size-param|index .* out of bounds"),
            ("Use after free", r"use-after-(free|return|scope)"),
            ("Double free", r"double-free"),
            ("Null pointer dereference", r"null pointer|SEGV on unknown address 0x0+\b"),
            ("Misaligned access", r"misaligned"),
            ("Memory leak", r"leak"),
            ("Integer overflow", r"signed integer overflow"),
            ("Other numeric issues", r"shift|outside the range of representable|division by zero|divide-by-zero|division of .* cannot be represented"),
            ("Reachable unreachable point", r"unreachable program point"),
            ("Invalid stack allocation", r"variable length array|stack-overflow"),
            ("Uninitialized value", r"uninitialized"),
            ("Division crash", r"^FPE")]
PANIC_CATEGORY = {"index": "Buffer overflow", "overflow": "Integer overflow", "divide-by-zero": "Other numeric issues",
                  "unsafe-precondition": "Violated precondition of an unsafe Rust function"}


def excluded(kind):
    for name, rx in EXCLUDED:
        if re.search(rx, kind):
            return name
    return ""


def category(tool, kind):
    if tool == "panic":
        return PANIC_CATEGORY.get(kind, "Other panic")
    for name, rx in CATEGORY:
        if re.search(rx, kind):
            return name
    return "other"


class Code:
    def __init__(self, marks, own, by_name=False):
        self.marks, self.own = marks, set(own)
        self.names = {os.path.basename(f) for f in own} if by_name else set()

    def rel(self, path):
        path = os.path.normpath(path)
        for m in self.marks:
            if m in path:
                return path.split(m)[-1]
        return None if path.startswith("/") else path

    def is_own(self, rel):
        return rel is not None and (rel in self.own or os.path.basename(rel) in self.names)

    def frames(self, lines):
        fr = []
        for l in lines:
            m = FRAME.search(l)
            if m and self.rel(m.group(2)) is not None and m.group(2).startswith("/"):
                fr.append((m.group(1), self.rel(m.group(2)), m.group(3)))
        return fr


def finding(tool, kind, frames, code, site=None):
    if site is None:
        skip = tool == "lsan" or kind.startswith("requested allocation size")
        cand = [f for f in frames if not (skip and ALLOC.match(f[0]))] or frames
        site = cand[0] if cand else ("?", "?", "?")
    own = site if code.is_own(site[1]) else next((f for f in frames if code.is_own(f[1])), None)
    return {"tool": tool, "kind": kind, "function": site[0], "file": site[1], "line": site[2], "own": bool(own),
            "own_location": f"{own[1]}:{own[2]}" if own else ""}


def sanitizer(text, code):
    out, lines = [], text.split("\n")
    blank = lambda i: next((j for j in range(i + 1, len(lines)) if lines[j].strip() == ""), len(lines))
    for i, l in enumerate(lines):
        m = "AddressSanitizer" in l and re.search(r"ERROR: AddressSanitizer: (.+?)(?: on (?:unknown )?address| on 0x| at pc|\s*\(|$)", l)
        if m:
            kind = re.sub(r"\b\d+\b", "N", re.sub(r"0x[0-9a-f]+", "A", m.group(1))).strip()
            if kind not in CRASH:
                out.append(finding("asan", kind, code.frames(lines[i + 1:blank(i)]), code))
        m = ("LeakSanitizer:" in l and "detected memory leaks" not in l and
             re.search(r"ERROR: LeakSanitizer: (.+?)(?: on (?:unknown )?address| on 0x| at pc|\s*\(|$)", l))
        if m and m.group(1) not in CRASH:
            kind = re.sub(r"\b\d+\b", "N", re.sub(r"0x[0-9a-f]+", "A", m.group(1))).strip()
            out.append(finding("lsan", kind, code.frames(lines[i + 1:blank(i)]), code))
        m = re.match(r"(Direct|Indirect) leak of", l)
        if m:
            out.append(finding("lsan", m.group(1).lower() + " leak", code.frames(lines[i + 1:blank(i)]), code))
        m = "runtime error:" in l and re.match(r"(\S+?):(\d+):\d+: runtime error: (.*)", l)
        if m:
            kind = re.sub(r"-?\b\d+\b", "N", re.sub(r"'[^']*'", "T", re.sub(r"0x[0-9a-f]+", "A", m.group(3))))[:90]
            kind = FLOAT.sub("N", kind)
            end = next((j for j in range(i + 1, len(lines)) if lines[j].startswith("SUMMARY")), len(lines))
            fr = code.frames(lines[i + 1:end]); f = code.rel(m.group(1)) or m.group(1)
            fn = next((x[0] for x in fr if x[1] == f and x[2] == m.group(2)), fr[0][0] if fr else "?")
            out.append(finding("ubsan", kind, fr, code, (fn, f, m.group(2))))
    return out


PANIC = [re.compile(r"thread '[^']*'(?: \(\d+\))? panicked at (\S+?):(\d+):\d+:\n(.*)"),
         re.compile(r"thread '[^']*'(?: \(\d+\))? panicked at '(.*)', (\S+?):(\d+):\d+")]
BT = re.compile(r"^\s+\d+: (\S+)\n\s+at (\S+?):(\d+)(?::\d+)?$", re.M)


def panic_kind(msg):
    m = msg.lower()
    if "index out of bounds" in m or "slice index" in m or "range end index" in m or "range start index" in m \
            or "is not a char boundary" in m or "out of range for slice" in m:
        return "index"
    if "overflow" in m:
        return "overflow"
    if "divide by zero" in m or "divisor of zero" in m:
        return "divide-by-zero"
    if "unwrap()" in m or "called `option::" in m or "called `result::" in m or "expect" in m:
        return "unwrap"
    if "unsafe precondition" in m or "misaligned pointer" in m or "null pointer dereference" in m:
        return "unsafe-precondition"
    return "explicit panic"


def panics(text, code):
    out = []
    for n, rx in enumerate(PANIC):
        for m in rx.finditer(text):
            file, line, msg = (m.group(1), m.group(2), m.group(3)) if n == 0 else (m.group(2), m.group(3), m.group(1))
            f = code.rel(file) or file
            fr = [(fn, code.rel(p), ln) for fn, p, ln in BT.findall(text[m.end():]) if code.rel(p) is not None and p.startswith("/")]
            x = finding("panic", panic_kind(msg), fr, code, ("?", f, line))
            x["message"] = re.sub(r"-?\b\d+\b", "N", msg.strip())[:90]
            out.append(x)
    return out


def msan(text, code):
    def frames(b):
        return [(f, code.rel(x.split(":")[0]), (x.split(":") + ["0"])[1]) for f, x in re.findall(r"^\s+#\d+ \S+ in (\S+) (\S+)", b, re.M)]

    def first_own(fr):
        return next(((x, l, f) for f, x, l in fr if code.is_own(x)), None)
    out = []
    for b in re.split(r"(?===\d+==\s*(?:WARNING|ERROR): MemorySanitizer)", text)[1:]:
        k = re.search(r"MemorySanitizer:? ([^\n(]*)", b).group(1)
        k = re.split(r" on | at ", k)[0].strip()[:60]
        parts = re.split(r"\n\s*Uninitialized value was ", b)
        org = first_own(frames(parts[-1])) if len(parts) > 1 else None
        out.append({"kind": k, "use": first_own(frames(parts[0])), "origin": org})
    return out


def valgrind(text, code):
    out = []
    VF = r"(?:at|by) 0x[0-9A-F]+: (\S+) \(([^():]+):(\d+)\)"

    def first_own(fr):
        return next(((code.rel(x) or x, l, f) for f, x, l in fr if code.is_own(code.rel(x) or x)), None)
    for b in re.split(r"==\d+== \n", text):
        b = re.sub(r"==\d+== ?", "", b)
        m = re.search(r"^(Conditional jump or move depends on uninitialised|Use of uninitialised value|Syscall param \S+ (?:points to|contains) uninitialised"
                      r"|Invalid (?:read|write|free)|Process terminating with default action of signal \d+)", b, re.M)
        if not m:
            continue
        q = b[m.start():].split(" Uninitialised value was created", 1)
        out.append({"kind": m.group(1), "use": first_own(re.findall(VF, q[0])), "origin": first_own(re.findall(VF, q[1])) if len(q) > 1 else None})
    return out


def both_tools(ms, vg):
    fn = lambda loc: (loc[0], loc[2]) if loc else None
    vu = [x for x in vg if "ninitialised" in x["kind"]]
    v_use = {fn(x["use"]) for x in vu} - {None}; v_org = {fn(x["origin"]) for x in vu} - {None}
    out = []
    for x in ms:
        if x["kind"].startswith("FPE"):
            if x["use"] and any(v["kind"].endswith("signal 8") and v["use"] and v["use"][:2] == x["use"][:2] for v in vg):
                out.append({"tool": "msan+valgrind", "kind": "FPE", "function": x["use"][2], "file": x["use"][0], "line": x["use"][1],
                            "own": True, "own_location": f"{x['use'][0]}:{x['use'][1]}"})
        elif "uninit" in x["kind"]:
            if (x["use"] and fn(x["use"]) in v_use) or (x["origin"] and fn(x["origin"]) in v_org):
                loc = x["use"] or x["origin"]
                out.append({"tool": "msan+valgrind", "kind": "use of uninitialized value", "function": loc[2], "file": loc[0], "line": loc[1],
                            "own": True, "own_location": f"{loc[0]}:{loc[1]}"})
    return out
