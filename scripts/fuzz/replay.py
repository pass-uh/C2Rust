#!/usr/bin/env python3
import glob, hashlib, json, multiprocessing, os, re, shutil, signal, subprocess, sys, tempfile, time
from common import *

WORKERS = int(os.environ.get("WORKERS", "8"))
SYM = "symbolize=1:external_symbolizer_path=/usr/bin/addr2line"
MS = "halt_on_error=0:exit_code=0:handle_sigfpe=1:allocator_may_return_null=1:external_symbolizer_path=/usr/bin/llvm-symbolizer-18"
C_RUNS = [("asan", "asan", {"ASAN_OPTIONS": "abort_on_error=1:halt_on_error=0:detect_leaks=0:" + SYM}, 10),
          ("ubsan", "ubsan", {"UBSAN_OPTIONS": "halt_on_error=0:print_stacktrace=1:" + SYM}, 10),
          ("lsan", "lsan", {"LSAN_OPTIONS": SYM}, 10),
          ("msan", "msan", {"MSAN_OPTIONS": MS}, 30),
          ("valgrind", "plain", {}, 60)]
R_RUNS = [("asan", "asan", {"ASAN_OPTIONS": "abort_on_error=1:halt_on_error=0:detect_leaks=1:" + SYM}, 10),
          ("checks", "checks", {"RUST_BACKTRACE": "1"}, 10),
          ("msan", "msan", {"MSAN_OPTIONS": MS, "RUST_BACKTRACE": "0"}, 30),
          ("valgrind", "checks", {"RUST_BACKTRACE": "0"}, 60)]
VG = ["valgrind", "--tool=memcheck", "--track-origins=yes", "--leak-check=no", "--error-limit=no", "--num-callers=30", "--fullpath-after="]


def run(t, exe, inp, env, limit, valgrind=False, keep_out=False):
    tmp = tempfile.mkdtemp(prefix="rp", dir="/tmp"); cwd = f"{tmp}/w"
    if t["workdir"]:
        shutil.copytree(f"{HERE}/workdirs/{t['program']}", cwd)
    else:
        os.mkdir(cwd)
    os.mkdir(f"{tmp}/q")
    e = {k: v for k, v in os.environ.items() if not k.endswith("SAN_OPTIONS")}
    e["CQ_WORK"] = f"{tmp}/q/w"
    for k, v in env.items():
        e[k] = f"{v}:log_path={tmp}/rep" if k.endswith("SAN_OPTIONS") else v
    path = inp
    if t["input"] == "file" and t["suffix"]:
        path = f"{tmp}/input{t['suffix']}"; shutil.copy(inp, path)
    a = run_args(t, exe, path)
    if valgrind:
        a = VG + [f"--log-file={tmp}/rep.vg.%p"] + a
    si = subprocess.DEVNULL if t["input"] == "file" else open(inp, "rb")
    with open(f"{tmp}/out", "wb") as fo, open(f"{tmp}/err", "wb") as fe:
        p = subprocess.Popen(a, cwd=cwd, stdin=si, stdout=fo if keep_out else subprocess.DEVNULL, stderr=fe, env=e, start_new_session=True)
        try:
            rc = p.wait(timeout=limit)
        except subprocess.TimeoutExpired:
            rc = "timeout"
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        p.wait()
    if si is not subprocess.DEVNULL:
        si.close()
    out = open(f"{tmp}/out", "rb").read() if rc != "timeout" else b""
    out = out.replace(exe.encode(), os.path.basename(exe).encode())
    out = re.sub(rb"/tmp/rp[\w./]*", b"TMP", out)
    text = open(f"{tmp}/err", "rb").read()[-200000:].decode("utf-8", "replace")
    text += "".join(open(f, errors="replace").read(300000) for f in sorted(glob.glob(f"{tmp}/rep*")))
    shutil.rmtree(tmp, ignore_errors=True)
    return rc, hashlib.sha256(out).hexdigest()[:16], text


def replay_one(job):
    t, i = job
    w = work_dir(t); inp = f"{w}/pool/{i}"; rec = {}
    os.makedirs(f"{w}/replay/reports/{i}", exist_ok=True)
    for side in sides(t):
        b = f"{w}/build/{side}"; r = {}
        for name, build, env, limit in (C_RUNS if side == "c" else R_RUNS):
            if not os.path.exists(f"{b}/{build}"):
                continue
            env = dict(env)
            if side != "c" and name == "checks" and t["benchmark"] == "CoreUtils":
                env["LD_PRELOAD"] = f"{WORK}/helpers/keep_backtrace.so"
            rc, _, text = run(t, f"{b}/{build}", inp, env, limit, valgrind=name == "valgrind")
            r[name] = rc
            if text.strip():
                open(f"{w}/replay/reports/{i}/{side}.{name}.txt", "w").write(text)
        exe = f"{w}/replay/bin/{side}/{t['name']}"
        r["output"] = [run(t, exe, inp, {"RUST_BACKTRACE": "0"}, 10, keep_out=True)[:2] for _ in range(3)]
        rec[side] = r
    return i, rec


def make_pool(t):
    w = work_dir(t); src = {}
    shutil.rmtree(f"{w}/pool", ignore_errors=True); os.makedirs(f"{w}/pool")
    files = [("test", f) for f in sorted(glob.glob(f"{WORK}/seeds/{t['benchmark']}/{t['program']}/*"))]
    for s in sides(t):
        files += [("fuzzing " + s, f) for k in ("queue", "crashes", "hangs") for f in sorted(glob.glob(f"{w}/fuzz/{s}/cmin/{k}/*")) if os.path.isfile(f)]
    for origin, f in files:
        i = hashlib.sha1(open(f, "rb").read()).hexdigest()[:16]
        if i not in src:
            shutil.copy(f, f"{w}/pool/{i}")
        src.setdefault(i, []).append(origin)
    return src


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: replay.py <benchmark> [program]")
    for t in targets(*sys.argv[1:3]):
        w = work_dir(t)
        if not sides(t):
            print(f"{t['program']}: nothing built"); continue
        src = make_pool(t)
        shutil.rmtree(f"{w}/replay", ignore_errors=True)
        for s in sides(t):
            os.makedirs(f"{w}/replay/bin/{s}")
            shutil.copy(f"{w}/build/{s}/{'plain' if s == 'c' else 'checks'}", f"{w}/replay/bin/{s}/{t['name']}")
        t0 = time.time()
        with multiprocessing.Pool(WORKERS) as mp, open(f"{w}/replay/records.jsonl", "w") as fh:
            for i, rec in mp.imap_unordered(replay_one, [(t, i) for i in sorted(src)]):
                fh.write(json.dumps({"input": i, "sources": sorted(set(src[i])), "runs": rec}) + "\n")
        for d in glob.glob(f"{w}/replay/reports/*"):
            if not os.listdir(d):
                os.rmdir(d)
        print(f"{t['program']}: {len(src)} inputs on {len(sides(t))} builds, {int(time.time() - t0)} s", flush=True)
