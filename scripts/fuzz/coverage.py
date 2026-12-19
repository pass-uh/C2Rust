#!/usr/bin/env python3
import csv, glob, json, multiprocessing, os, shutil, signal, subprocess, sys, tempfile
from common import *

WORKERS = int(os.environ.get("WORKERS", "8"))
NAMES = {"c": "C", "c2rust": "C2Rust", "c2saferrust": "C2SaferRust", "claude_code": "Claude Code", "uutils": "uutils",
         "sactor": "SACTOR", "pr2": "PR2", "rustmap": "RustMap", "laertes": "Laertes", "smartc2rust": "SmartC2Rust",
         "actor_claude": "ACTOR Claude Code", "actor_codex": "ACTOR Codex"}
COLUMNS = ["benchmark", "program", "implementation", "counted_files", "test_inputs", "all_inputs", "branches",
           "branches_covered_tests", "branch_pct_tests", "branches_covered_all", "branch_pct_all", "lines",
           "lines_covered_tests", "line_pct_tests", "lines_covered_all", "line_pct_all"]


def run(job):
    t, exe, inp, raw, limit = job
    tmp = tempfile.mkdtemp(prefix="cv", dir="/tmp"); cwd = f"{tmp}/w"
    if t["workdir"]:
        shutil.copytree(f"{HERE}/workdirs/{t['program']}", cwd)
    else:
        os.mkdir(cwd)
    os.mkdir(f"{tmp}/q")
    name = os.path.basename(inp)
    env = dict(os.environ, CQ_WORK=f"{tmp}/q/w", LLVM_PROFILE_FILE=f"{raw}/{name}_%p.profraw")
    path = inp
    if t["input"] == "file" and t["suffix"]:
        path = f"{tmp}/input{t['suffix']}"; shutil.copy(inp, path)
    si = subprocess.DEVNULL if t["input"] == "file" else open(inp, "rb")
    p = subprocess.Popen(run_args(t, exe, path), cwd=cwd, stdin=si, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         env=env, start_new_session=True)
    try:
        p.wait(timeout=limit)
    except subprocess.TimeoutExpired:
        pass
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    p.wait()
    for k, f in enumerate(glob.glob(f"{tmp}/**/*.profraw", recursive=True)):
        shutil.move(f, f"{raw}/{name}_d{k}.profraw")
    shutil.rmtree(tmp, ignore_errors=True)


def measure(t, side, inputs, limit):
    w = work_dir(t); exe = f"{w}/build/{side}/cov"
    if side == "c":
        profdata, cov = "llvm-profdata-18", "llvm-cov-18"
    else:
        root = subprocess.run(["rustc", "+" + t["rust"][side]["toolchain"], "--print", "sysroot"],
                              capture_output=True, text=True).stdout.strip()
        profdata, cov = (f"{root}/lib/rustlib/{TRIPLE}/bin/{x}" for x in ("llvm-profdata", "llvm-cov"))
    raw = tempfile.mkdtemp(prefix="raw", dir="/tmp")
    with multiprocessing.Pool(WORKERS) as mp:
        mp.map(run, [(t, exe, i, raw, limit) for i in inputs], chunksize=4)
    files = {}
    profiles = sorted(glob.glob(f"{raw}/*.profraw"))
    if profiles:
        open(f"{raw}/list", "w").write("\n".join(profiles) + "\n")
        subprocess.run([profdata, "merge", "-sparse", "-failure-mode=all", "-f", f"{raw}/list", "-o", f"{raw}/all.profdata"], check=True)
        out = subprocess.run([cov, "export", "-summary-only", exe, f"-instr-profile={raw}/all.profdata"],
                             capture_output=True, text=True).stdout
        bases = [code_dir(t, "c") + "/", f"{w}/build/c/tree_cov/", f"{w}/build/{side}/crate/"]
        for f in json.loads(out)["data"][0]["files"]:
            name = os.path.normpath(f["filename"])
            for b in bases:
                if name.startswith(b):
                    s = f["summary"]
                    files[name[len(b):]] = (s["branches"]["covered"], s["branches"]["count"], s["lines"]["covered"], s["lines"]["count"])
    shutil.rmtree(raw, ignore_errors=True)
    return files


def counted(files, rule):
    if rule == "all":
        return list(files)
    names = rule.split("; ")
    return [f for f in files if any(f == n or f.startswith(n + "/") for n in names)]


def pct(covered, total):
    return f"{100 * covered / total:.1f}" if total else ""


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: coverage.py <benchmark> [program]")
    benchmark = sys.argv[1]
    limit = 10 if benchmark == "RustMap" else 5
    tests = {}
    for e in csv.DictReader(open(f"{ART}/results/executions.csv")):
        if e["benchmark"] == benchmark and e["input_source"] == "test":
            tests.setdefault(e["program"], set()).add(e["input"])
    rules = {(r["program"], r["implementation"]): r["counted_files"]
             for r in csv.DictReader(open(f"{ART}/results/coverage.csv")) if r["benchmark"] == benchmark}
    rows = []
    for t in targets(*sys.argv[1:3]):
        w = work_dir(t); p = t["program"]
        shutil.rmtree(f"{w}/inputs", ignore_errors=True); os.makedirs(f"{w}/inputs")
        subprocess.run(["tar", "xJf", f"{ART}/inputs/{benchmark}/{p}.tar.xz", "-C", f"{w}/inputs"], check=True)
        everything = sorted(glob.glob(f"{w}/inputs/{p}/*"))
        only_tests = [i for i in everything if os.path.basename(i) in tests.get(p, set())]
        for side in ["c"] + sorted(t["rust"]):
            if not os.path.exists(f"{w}/build/{side}/cov"):
                print(f"{p} {side}: no coverage build"); continue
            rule = rules[(p, NAMES[side])]
            a, b = measure(t, side, only_tests, limit), measure(t, side, everything, limit)
            keep = counted(b, rule)
            total = lambda files, k: sum(files[f][k] for f in keep if f in files)
            br, ln = total(b, 1), total(b, 3)
            rows.append([benchmark, p, NAMES[side], rule, len(only_tests), len(everything), br,
                         total(a, 0) if br else "", pct(total(a, 0), br), total(b, 0) if br else "", pct(total(b, 0), br),
                         ln, total(a, 2), pct(total(a, 2), ln), total(b, 2), pct(total(b, 2), ln)])
            print(f"{p} {NAMES[side]}: branches {rows[-1][8]} -> {rows[-1][10]}, lines {rows[-1][13]} -> {rows[-1][15]}", flush=True)
    os.makedirs(f"{WORK}/{benchmark}/results", exist_ok=True)
    with open(f"{WORK}/{benchmark}/results/coverage.csv", "w", newline="") as f:
        csv.writer(f).writerows([COLUMNS] + rows)
