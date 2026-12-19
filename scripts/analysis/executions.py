#!/usr/bin/env python3
import collections, csv, json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fuzz"))
from common import *
import reports as R


def own_code(t, side):
    w = work_dir(t)
    if side == "c":
        src = code_dir(t, "c")
        if t["c"]["make_binary"]:
            files = [os.path.relpath(os.path.join(d, f), src) for d, _, fs in os.walk(src) for f in fs if f.endswith((".c", ".h", ".y", ".l"))]
            return R.Code([f"/build/c/tree_{b}/" for b in ("plain", "asan", "ubsan", "lsan", "msan")], files, by_name=True)
        return R.Code([src + "/"], t["c"]["sources"])
    crate = f"{w}/build/{side}/crate"; dirs = t["rust"][side]["own_dirs"]
    files = [os.path.relpath(os.path.join(d, f), crate) for d, _, fs in os.walk(crate) if "/target" not in d for f in fs if f.endswith(".rs") and f != "build.rs"]
    files = [f for f in files if not f.startswith("fuzz_harness/") and (not dirs or any(f.startswith(x) for x in dirs))]
    return R.Code([f"/build/{side}/crate/"], files)


def findings(t, side, i, code):
    def text(name):
        p = f"{work_dir(t)}/replay/reports/{i}/{side}.{name}.txt"
        return open(p, errors="replace").read() if os.path.exists(p) else ""
    fs = R.sanitizer(text("asan"), code)
    if side == "c":
        fs += R.sanitizer(text("ubsan"), code) + R.sanitizer(text("lsan"), code)
    else:
        fs += R.panics(text("checks"), code)
    fs += R.both_tools(R.msan(text("msan"), code), R.valgrind(text("valgrind"), code))
    for f in fs:
        f["excluded"] = R.excluded(f["kind"])
        f["category"] = "" if f["excluded"] else R.category(f["tool"], f["kind"])
        f["counted"] = f["own"] and not f["excluded"]
    return fs


def comparable(c_find, c_out, r_out):
    if any(f["counted"] for f in c_find):
        return "no, C defect"
    if any(f["excluded"] for f in c_find):
        return "no, C excluded diagnostic"
    if any(x[0] == "timeout" for x in c_out):
        return "no, C time limit"
    if any(isinstance(x[0], int) and x[0] < 0 for x in c_out):
        return "no, C signal"
    if len({tuple(x) for x in c_out}) > 1:
        return "no, C differs when repeated"
    if len({tuple(x) for x in r_out}) > 1:
        return "no, Rust differs when repeated"
    return "yes"


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: executions.py <benchmark> [program]")
    B = sys.argv[1]; rows = []; where = collections.defaultdict(set)
    label = lambda f: f"{f['category']} ({f['kind']}) {f['own_location'] or f['file'] + ':' + str(f['line'])}"
    for t in targets(*sys.argv[1:3]):
        rec = f"{work_dir(t)}/replay/records.jsonl"
        if not os.path.exists(rec):
            print(f"{t['program']}: no replay records"); continue
        if "c" not in sides(t):
            print(f"{t['program']}: C is not built, nothing to compare with"); continue
        codes = {s: own_code(t, s) for s in sides(t)}
        for r in map(json.loads, open(rec)):
            i = r["input"]; cf = findings(t, "c", i, codes["c"])
            for f in cf:
                where[(t["program"], "c", f["tool"], f["category"], f["kind"], f["excluded"], f["file"], f["line"], f["function"], f["own"])].add(i)
            cdef = sorted({label(f) for f in cf if f["counted"]})
            for s in sorted(r["runs"]):
                if s == "c": continue
                rf = findings(t, s, i, codes[s])
                for f in rf:
                    where[(t["program"], s, f["tool"], f["category"], f["kind"], f["excluded"], f["file"], f["line"], f["function"], f["own"])].add(i)
                rdef = sorted({label(f) for f in rf if f["counted"]})
                co, ro = r["runs"]["c"]["output"], r["runs"][s]["output"]
                rows.append({"benchmark": B, "program": t["program"], "implementation": s, "input": i,
                             "input_source": "test" if "test" in r["sources"] else "fuzzing",
                             "comparable": comparable(cf, co, ro), "c_reports": " | ".join(cdef),
                             "c_excluded_diagnostics": " | ".join(sorted({f["excluded"] for f in cf if f["excluded"]})),
                             "rust_runtime_report": "yes" if rdef else "no", "rust_reports": " | ".join(rdef),
                             "same_output": "yes" if co[0] == ro[0] else "no"})
    out = f"{WORK}/{B}/results"; os.makedirs(out, exist_ok=True)
    with open(f"{out}/executions.csv", "w", newline="") as f:
        w = csv.DictWriter(f, ["benchmark", "program", "implementation", "input", "input_source", "comparable", "c_reports", "c_excluded_diagnostics",
                               "rust_runtime_report", "rust_reports", "same_output"])
        w.writeheader(); w.writerows(rows)
    with open(f"{out}/reports.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["program", "implementation", "tool", "category", "type", "excluded_diagnostic", "file", "line", "function", "in_program_code", "inputs", "example_input"])
        for k, v in sorted(where.items(), key=lambda x: [str(y) for y in x[0]]):
            w.writerow(list(k[:9]) + ["yes" if k[9] else "no", len(v), sorted(v)[0]])
    n = collections.Counter(r["comparable"] for r in rows)
    print(f"{len(rows)} executions:", ", ".join(f"{k} {v}" for k, v in sorted(n.items())))
    print(f"{len(where)} reported locations, see {out}/reports.csv")
