import base64
import glob
import hashlib
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tarfile
import tomllib
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, f"{HERE}/../fuzz")
from common import WORK, code_dir, targets

HARNESSES = f"{HERE}/../fuzz/harnesses"
RUSTFLAGS = "-C debug-assertions=on -C overflow-checks=on"
d64 = base64.b64decode


def sh(cmd, env=None, timeout=3600):
    e = dict(os.environ)
    e.update(env or {})
    r = subprocess.run(cmd, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
    return r.returncode == 0, r.stdout.decode("utf-8", "replace")


def errors(log):
    lines = log.splitlines()
    keep, i = [], 0
    while i < len(lines):
        if re.search(r"\berror\b", lines[i], re.I):
            keep += lines[i:i + 12]
            i += 12
        else:
            i += 1
    return "\n".join(keep or lines[-12:])[:1800] or "the compiler printed nothing"


def build_c(t, out, harness):
    src, c = code_dir(t, "c"), t["c"]
    files = [f"{src}/{x}" for x in c["sources"]]
    if harness:
        files.append(f"{HARNESSES}/{t['benchmark']}/{t['program']}/c.c")
    flags = [x.replace("{SRC}", src) for x in c["cflags"] if harness or "--wrap" not in x]
    return sh(["clang", "-g", "-O0", "-w"] + flags + files + c["libs"] + ["-o", out])


def build_rust(t, impl, out, harness):
    r = t["rust"][impl]
    crate = out + "_crate"
    if not os.path.isdir(crate):
        shutil.copytree(code_dir(t, impl), crate, symlinks=True, ignore=shutil.ignore_patterns("target", "fuzz_harness"))
        subprocess.run(["chmod", "-R", "u+w", crate])
        if t["benchmark"] == "CRUST-Bench":
            shutil.copy(f"{HARNESSES}/CRUST-Bench/Cargo.lock", f"{crate}/Cargo.lock")
            open(f"{crate}/Cargo.toml", "a").write("\n[workspace]\n")
        elif harness:
            entry = f"{crate}/{r['entry']}"
            rel = os.path.relpath(f"{crate}/fuzz_harness/fuzz_harness.rs", os.path.dirname(entry))
            open(entry, "a").write(f'\n#[path = "{rel}"]\nmod fuzz_harness;\n')
    if harness:
        os.makedirs(f"{crate}/fuzz_harness", exist_ok=True)
        name = "main.rs" if t["benchmark"] == "CRUST-Bench" else "fuzz_harness.rs"
        shutil.copy(f"{HARNESSES}/{t['benchmark']}/{t['program']}/{impl}.rs", f"{crate}/fuzz_harness/{name}")
    env = {"CARGO_TERM_COLOR": "never", "RUSTFLAGS": RUSTFLAGS}
    cfg = f"{crate}/.cargo/config.toml"
    if os.path.exists(cfg):
        env.update({k: v for k, v in tomllib.load(open(cfg, "rb")).get("env", {}).items() if isinstance(v, str)})
    ok, log = sh(["cargo", "+" + r["toolchain"], "build", "--manifest-path", f"{crate}/{r['manifest']}", "--bin", r["bin"],
                  "--target-dir", f"{crate}/target"], env)
    if ok:
        shutil.copy(f"{crate}/target/debug/{r['bin']}", out)
    return ok, log


def build(t, work):
    os.makedirs(f"{work}/bin", exist_ok=True)
    built = {}
    for side in ["c"] + list(t["rust"]):
        if t["benchmark"] == "CoreUtils" and not os.path.exists(f"{work}/bin/{side}_direct"):
            direct = f"{work}/bin/{side}_direct"
            ok, log = build_c(t, direct, False) if side == "c" else build_rust(t, side, direct, False)
            if not ok:
                sys.exit(f"{side} does not build without the harness\n{errors(log)}")
        out = f"{work}/bin/{side}"
        ok, log = build_c(t, out, True) if side == "c" else build_rust(t, side, out, True)
        built[side] = "" if ok else errors(log)
    return built


def convert(tests, work):
    seeds = f"{work}/seeds"
    shutil.rmtree(seeds, ignore_errors=True)
    os.makedirs(seeds)
    ok, log = sh(["python3", "-I", f"{work}/converter.py", tests, seeds], timeout=3600)
    names = sorted(os.path.basename(p) for p in glob.glob(f"{seeds}/*"))
    return [n for n in names if not n.endswith(".expected") and n != "seed_sources.tsv"], log


def run(argv, exe, cwd, env, stdin, stdout, data, timeout):
    def start():
        os.setsid()
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        if stdin == "closed":
            os.close(0)
        if stdout == "closed":
            os.close(1)
    p = subprocess.Popen(argv, executable=exe, cwd=cwd, env=env, stderr=subprocess.DEVNULL, preexec_fn=start,
                         stdin=subprocess.PIPE if stdin == "pipe" else subprocess.DEVNULL if stdin == "closed" else stdin,
                         stdout=subprocess.PIPE if stdout == "pipe" else subprocess.DEVNULL if stdout == "closed" else stdout)
    late = False
    try:
        out, _ = p.communicate(data if stdin == "pipe" else None, timeout=timeout)
    except subprocess.TimeoutExpired:
        late = True
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        out, _ = p.communicate()
    except BrokenPipeError:
        out = p.stdout.read() if p.stdout else b""
        p.wait()
    return out or b"", p.returncode, late


def listing(w):
    res = []
    for root, dirs, files in os.walk(w):
        for n in sorted(dirs + files):
            p = os.path.join(root, n)
            rel = os.path.relpath(p, w)
            if os.path.islink(p):
                res.append([rel, "link", os.readlink(p)])
            elif os.path.isdir(p):
                res.append([rel, "dir", ""])
            elif os.path.isfile(p):
                try:
                    h, size = hashlib.sha256(), 0
                    with open(p, "rb") as f:
                        for part in iter(lambda: f.read(1 << 20), b""):
                            h.update(part)
                            size += len(part)
                    res.append([rel, size, h.hexdigest()[:12]])
                except OSError:
                    res.append([rel, "unreadable", ""])
            else:
                res.append([rel, "other", ""])
    return sorted(res)


def clean(w):
    for p in (w, w + ".in", w + ".out"):
        if os.path.isdir(p) and not os.path.islink(p):
            subprocess.run(["chmod", "-R", "u+rwx", p], stderr=subprocess.DEVNULL)
            shutil.rmtree(p, ignore_errors=True)
        elif os.path.lexists(p):
            os.unlink(p)


def direct(u, rec, exe, w):
    r = json.load(open(rec))
    clean(w)
    os.makedirs(w)
    cwd, wb = r["cwd"].encode(), w.encode()
    by_inode = {}
    for k, f in r["files"].items():
        p = d64(k)
        if p.startswith(cwd + b"/"):
            p = p[len(cwd) + 1:]
        if p.startswith(b"/") or b".." in p.split(b"/") or p in (b"", b"-", b"."):
            continue
        dst = os.path.join(wb, p)
        if f["kind"] == "reg":
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            open(dst, "wb").write(d64(f.get("data", "")))
            os.chmod(dst, f.get("mode", 0o644) & 0o7777)
            by_inode[json.dumps(f.get("ino"))] = dst
        elif f["kind"] == "dir":
            os.makedirs(dst, exist_ok=True)
            os.chmod(dst, f.get("mode", 0o755) & 0o7777)
    args = [d64(a).replace(cwd, wb) for a in r["args"]]
    env = {"PATH": "/usr/bin:/bin"}
    for k in ("LC_ALL", "LANG", "POSIXLY_CORRECT", "_POSIX2_VERSION", "TZ", "PWD"):
        if k in r["env"]:
            env[k] = r["env"][k].replace(r["cwd"], w)
    data = d64(r.get("stdin_data", ""))
    fds = []
    kind = r.get("stdin")
    if kind in ("fifo", "sock"):
        stdin = "pipe"
    elif kind == "closed":
        stdin = "closed"
    else:
        if kind == "reg":
            open(w + ".in", "wb").write(data)
        stdin = os.open(w + ".in" if kind == "reg" else "/dev/null", os.O_RDONLY)
        fds.append(stdin)
    kind = r.get("stdout")
    outfile = None
    if kind == "reg":
        same = by_inode.get(json.dumps(r.get("stdout_ino")))
        if same:
            stdout = os.open(same, os.O_WRONLY | (os.O_APPEND if r.get("stdout_append") else 0))
        else:
            outfile = w + ".out"
            stdout = os.open(outfile, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
        fds.append(stdout)
    elif kind in ("chr:1:3", "chr:1:7"):
        stdout = os.open("/dev/null" if kind == "chr:1:3" else "/dev/full", os.O_WRONLY)
        fds.append(stdout)
    else:
        stdout = "closed" if kind == "closed" else "pipe"
    try:
        out, code, late = run([u.encode()] + args, exe, w, env, stdin, stdout, data, 2 if u == "tail" else 20)
    finally:
        for fd in fds:
            os.close(fd)
    if outfile:
        out = b"[W.out]" + open(outfile, "rb").read()
    res = dict(stdout=out.decode("latin-1"), exit=code, timeout=late, folder=listing(w))
    clean(w)
    return res


def through(t, seed, exe, w):
    clean(w)
    os.makedirs(os.path.dirname(w), exist_ok=True)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "CQ_WORK": w}
    out, code, late = run([t["program"]] + t["args"], exe, "/tmp", env, "pipe", "pipe", open(seed, "rb").read(), 20)
    if os.path.exists(w + ".out"):
        out += b"[W.out]" + open(w + ".out", "rb").read()
    folder = listing(w) if os.path.isdir(w) else []
    clean(w)
    return dict(stdout=out.decode("latin-1"), exit=code, timeout=late, folder=folder)


def differences(d, h, repeatable):
    why = []
    if repeatable and d["stdout"] != h["stdout"]:
        why.append("stdout")
    if not d["timeout"] and d["exit"] != h["exit"]:
        why.append(f"exit {d['exit']} vs {h['exit']}")
    if d["folder"] != h["folder"]:
        why.append("folder")
    if h["timeout"]:
        why.append("the harness run did not end")
    return why


def show(r):
    text = f"stdout {r['stdout'][:700]!r}, exit code {r['exit']}"
    if r["timeout"]:
        text += ", stopped after 2 seconds"
    return text + f", working folder afterwards {json.dumps(r['folder'])[:700]}"


def short(b, n):
    return repr(b[:n]) + (f"...({len(b)} bytes)" if len(b) > n else "")


def summary(script, rec):
    r = json.load(open(rec))
    s = {"test": script, "args": [short(d64(a), 80) for a in r["args"]], "cwd": r["cwd"], "env": r["env"], "stdin": r.get("stdin")}
    if "stdin_data" in r:
        s["stdin_data"] = short(d64(r["stdin_data"]), 60)
    s["stdout"] = r.get("stdout")
    if r.get("stdout_append"):
        s["stdout_append"] = True
    files = {}
    for k, f in r["files"].items():
        x = {"kind": f["kind"], "mode": oct(f.get("mode", 0))}
        if "data" in f:
            x["data"] = short(d64(f["data"]), 40)
        if f.get("unreadable"):
            x["unreadable"] = True
        if f.get("ino") == r.get("stdout_ino") and r.get("stdout") == "reg":
            x["is_stdout"] = True
        files[short(d64(k), 80)] = x
    if files:
        s["files"] = files
    return json.dumps(s)


def check_coreutils(t, work, tests, seeds, log):
    u = t["program"]
    calls = [(os.path.basename(os.path.dirname(j)), j) for j in sorted(glob.glob(f"{tests}/*/*.json"))]
    name = lambda script, j: f"{script}__{os.path.basename(j)[:-5]}"
    scripts = sorted({s for s, _ in calls})
    failed, first = set(), None
    for side in ["c"] + list(t["rust"]):
        cache = f"{work}/direct_{side}.json"
        if not os.path.exists(cache):
            both = []
            for k in (1, 2):
                with ThreadPoolExecutor(8) as ex:
                    both.append(list(ex.map(lambda c: direct(u, c[1], f"{work}/bin/{side}_direct", f"/tmp/cqp/{side}/{u}/{name(*c)}/w"), calls)))
            json.dump(both, open(cache, "w"))
        first_run, second_run = json.load(open(cache))
        present = [c for c in calls if name(*c) in seeds]
        with ThreadPoolExecutor(8) as ex:
            got = dict(zip([name(*c) for c in present],
                           ex.map(lambda c: through(t, f"{work}/seeds/{name(*c)}", f"{work}/bin/{side}", f"/tmp/cqp/{side}/{u}/{name(*c)}/w"), present)))
        for i, (script, j) in enumerate(calls):
            cid, d = name(script, j), first_run[i]
            version = "C" if side == "c" else f"the Rust version {side}"
            test = f"{script}, the call {summary(script, j)}"
            if cid not in got:
                bad = dict(version=version, test=test, harness_input="none", without="the call gives one input file",
                           **{"with": f"the converter wrote no input file named {cid}. The converter printed:\n" + log[-3000:]})
            else:
                why = differences(d, got[cid], d["stdout"] == second_run[i]["stdout"])
                if not why:
                    continue
                bad = dict(version=version, test=test, harness_input=open(f"{work}/seeds/{cid}", "rb").read()[:1500].hex(),
                           without=show(d), **{"with": show(got[cid]) + f" (differs in: {'; '.join(why)})"})
            failed.add(script)
            first = first or bad
    passing = [s for s in scripts if s not in failed]
    return first, passing, len(scripts)


def check_crust(t, work, seeds):
    sides = ["c"] + list(t["rust"])
    passing, first = [], None
    for s in seeds:
        data = open(f"{work}/seeds/{s}", "rb").read()
        out = {}
        for side in sides:
            o, code, late = run([side], f"{work}/bin/{side}", work, None, "pipe", "pipe", data, 20)
            out[side] = [code, o.decode("latin-1")]
        expected = f"{work}/seeds/{s}.expected"
        want = [l.strip() for l in open(expected, errors="replace").read().splitlines() if l.strip()] if os.path.exists(expected) else None
        printed = [l.strip() for l in out["c"][1].splitlines()]
        why, version = [], "C"
        if want is None:
            why.append("no .expected file")
        elif [w for w in want if w not in printed]:
            why.append("C does not print the asserted lines " + "; ".join(w for w in want if w not in printed)[:300])
        if out["c"][0] != 0:
            why.append(f"the C side exits with {out['c'][0]}")
        for side in sides[1:]:
            if out[side] != out["c"]:
                why.append("idiomatic differs from C")
                version = "C" if why[0] != "idiomatic differs from C" else "idiomatic"
        if not why:
            passing.append(s)
        elif not first:
            shown = out["c" if version == "C" else sides[1]]
            first = dict(version=version, test=s, harness_input=data[:1500].hex(),
                         without="the test asserts the lines " + json.dumps(want) + "; the C side printed " + json.dumps([out["c"][0], out["c"][1][:600]]),
                         **{"with": f"through the harness on {version}: exit code and output {json.dumps([shown[0], shown[1][:600]])}; the check says: {' | '.join(why)}"})
    return first, passing, len(seeds)


def tests_folder(t, work):
    tests = f"{work}/tests"
    if not os.path.isdir(tests):
        if t["benchmark"] == "CoreUtils":
            tarfile.open(f"{HERE}/tests/CoreUtils/{t['program']}.tar.xz").extractall(tests, filter="data")
        else:
            shutil.copytree(f"{HERE}/tests/CRUST-Bench/{t['program']}", tests)
    return tests


def main():
    t = targets(sys.argv[2], sys.argv[3])[0]
    work = f"{WORK}/harness/{t['benchmark']}/{t['program']}"
    report = f"{work}/report.json"
    if sys.argv[1] == "build":
        json.dump({"built": build(t, work)}, open(report, "w"))
        return
    rep = json.load(open(report))
    names = {"c": "C"} if t["benchmark"] == "CoreUtils" else {"c": "C", "sactor": "idiomatic"}
    bad = next((s for s, log in rep["built"].items() if log), None)
    seeds, log = convert(tests_folder(t, work), work)
    if bad:
        version = names.get(bad, f"the Rust version {bad}")
        first = dict(version=version, test="the build of the harness", harness_input="none", without="the program builds on its own",
                     **{"with": f"the harness of {version} does not compile. The compiler said:\n" + rep["built"][bad]})
        passing, limit = [], 0
    elif not seeds:
        first = dict(version="C", test="every test", harness_input="none", without="every test gives one input file",
                     **{"with": "the converter wrote no input file. It printed:\n" + log[-3000:]})
        passing, limit = [], 0
    elif t["benchmark"] == "CoreUtils":
        first, passing, limit = check_coreutils(t, work, f"{work}/tests", seeds, log)
    else:
        first, passing, limit = check_crust(t, work, seeds)
    if first:
        first["passing_tests"] = ", ".join(passing) or "no test yet"
    json.dump({"built": rep["built"], "failure": first, "passing": len(passing), "tests": limit}, open(report, "w"), indent=1)


if __name__ == "__main__":
    main()
