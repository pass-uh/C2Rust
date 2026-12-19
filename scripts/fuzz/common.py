import json, os, sys

ART = os.environ.get("ARTIFACT", "/artifact")
WORK = os.environ.get("WORK", "/work")
HERE = os.path.dirname(os.path.abspath(__file__))
TRIPLE = "x86_64-unknown-linux-gnu"


def targets(benchmark, program=None):
    ts = [t for t in json.load(open(f"{HERE}/targets.json")) if t["benchmark"] == benchmark]
    if program:
        ts = [t for t in ts if t["program"] == program]
    if not ts:
        sys.exit(f"no program for {benchmark} {program or ''} in targets.json")
    return ts


def code_dir(t, impl):
    return f"{ART}/code/{t['benchmark']}/{t['program']}/{impl}"


def work_dir(t):
    return f"{WORK}/{t['benchmark']}/{t['program']}"


def sides(t):
    w = work_dir(t)
    return [s for s in ["c"] + sorted(t["rust"]) if os.path.exists(f"{w}/build/{s}/fuzz")]


def run_args(t, exe, input_path):
    a = [exe] + t["args"]
    if t["input"] == "file":
        a.append(input_path)
    return a
