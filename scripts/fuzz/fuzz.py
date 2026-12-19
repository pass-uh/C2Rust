#!/usr/bin/env python3
import glob, os, shutil, subprocess, sys, time
from common import *

SECS = os.environ.get("SECONDS_PER_CAMPAIGN", "3600")
JOBS = int(os.environ.get("JOBS", "4"))
AFL_ENV = {"AFL_SKIP_CPUFREQ": "1", "AFL_I_DONT_CARE_ABOUT_MISSING_CRASHES": "1", "AFL_NO_UI": "1", "AFL_NO_AFFINITY": "1"}


def rust_afl():
    d = glob.glob(os.environ.get("XDG_DATA_HOME", "/opt/share") + "/afl.rs/rustc-1.96.1-*/afl.rs-*/afl/bin")
    return d[0]


def campaign(t, side, cpu):
    w = work_dir(t); b = f"{w}/build/{side}"; d = f"{w}/fuzz/{side}"
    shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
    s = t["c"] if side == "c" else t["rust"][side]
    seeds = f"{WORK}/seeds/{t['benchmark']}/{t['program']}"
    tmp = f"/tmp/afl_{t['program']}_{side}"; os.makedirs(tmp, exist_ok=True)
    env = dict(os.environ, **AFL_ENV, **s["afl_env"], FRESH_DIR_WORK=f"{tmp}/work")
    if t["workdir"]:
        env["AFL_PRELOAD"] = f"{WORK}/helpers/fresh_dir.so"
        env["FRESH_DIR_TEMPLATE"] = f"{HERE}/workdirs/{t['program']}"
    if side == "c":
        afl, cmin, extra = "afl-fuzz", "afl-cmin", ["-c", f"{b}/cmplog"]
    else:
        afl, cmin, extra = rust_afl() + "/afl-fuzz", rust_afl() + "/afl-cmin.awk", []
        env["AFL_PATH"] = rust_afl()
    target = [f"{b}/fuzz"] + t["args"]; f_opt = []
    if t["input"] == "file" and t["suffix"]:
        f_opt = ["-f", f"{tmp}/input{t['suffix']}"]; target.append(f_opt[1])
    elif t["input"] == "file":
        target.append("@@")
    cmd = ["taskset", "-c", str(cpu), afl, "-M", "main", "-i", seeds, "-o", f"{d}/out", "-V", SECS, "-t", s["afl_timeout"]] + extra + f_opt + ["--"] + target
    script = f"""
{subprocess.list2cmdline(cmd)} > {d}/afl.log 2>&1
mkdir -p {d}/cmin_in {d}/cmin/crashes {d}/cmin/hangs
for f in {d}/out/main/queue/id:*; do [ -f "$f" ] && cp "$f" {d}/cmin_in/$(basename "$f" | cut -d, -f1); done
for k in crashes hangs; do for f in {d}/out/main/$k/id:*; do [ -f "$f" ] && cp "$f" {d}/cmin/$k/$(basename "$f" | cut -d, -f1); done; done
taskset -c {cpu} {cmin} -A -i {d}/cmin_in -o {d}/cmin/queue {' '.join(f_opt)} -- {subprocess.list2cmdline(target)} > {d}/cmin.log 2>&1
rm -rf {d}/cmin_in
"""
    return subprocess.Popen(["bash", "-c", script], cwd=d, env=env)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: fuzz.py <benchmark> [program]")
    todo = [(t, s) for t in targets(*sys.argv[1:3]) for s in sides(t)]
    todo.sort(key=lambda x: x[1] != "c")
    free = list(range(JOBS)); running = {}
    print(f"{len(todo)} campaigns, {SECS} s each, {JOBS} at a time", flush=True)
    while todo or running:
        for k, (cpu, p, d) in list(running.items()):
            if p.poll() is None:
                continue
            st = {}
            if os.path.exists(f"{d}/out/main/fuzzer_stats"):
                st = {l.split(":", 1)[0].strip(): l.split(":", 1)[1].strip() for l in open(f"{d}/out/main/fuzzer_stats") if ":" in l}
            print(f"{k[0]} {k[1]}: execs {st.get('execs_done', '?')} saved {st.get('corpus_count', '?')} crashes {st.get('saved_crashes', '?')} "
                  f"hangs {st.get('saved_hangs', '?')} after afl-cmin {len(glob.glob(d + '/cmin/queue/*'))}", flush=True)
            free.append(cpu); del running[k]
        while todo and free:
            t, s = todo.pop(0); cpu = free.pop(0)
            running[(t["program"], s)] = (cpu, campaign(t, s, cpu), f"{work_dir(t)}/fuzz/{s}")
        time.sleep(5)
