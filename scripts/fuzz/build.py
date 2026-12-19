#!/usr/bin/env python3
import os, re, shutil, subprocess, sys
try:
    import tomllib
except ImportError:
    tomllib = None
from common import *

MSAN = ["-fsanitize=memory", "-fsanitize-recover=memory", "-fsanitize-memory-track-origins=2", "-fno-omit-frame-pointer"]
C_BUILDS = [
    ("fuzz", "afl-clang-fast", [], {"AFL_DONT_OPTIMIZE": "1"}),
    ("cmplog", "afl-clang-fast", [], {"AFL_DONT_OPTIMIZE": "1", "AFL_LLVM_CMPLOG": "1"}),
    ("plain", "clang", [], {}),
    ("asan", "clang", ["-fsanitize=address", "-fsanitize-recover=address"], {}),
    ("ubsan", "clang", ["-fsanitize=undefined", "-fsanitize-recover=undefined"], {}),
    ("lsan", "clang", ["-fsanitize=leak"], {}),
    ("msan", "clang", MSAN, {"MSAN_OPTIONS": "halt_on_error=0:exit_code=0"}),
    ("cov", "clang", ["-fprofile-instr-generate", "-fcoverage-mapping"], {}),
]
ONLY = os.environ.get("BUILDS", "").split()
COV_FLAGS = {True: "-C instrument-coverage -Zcoverage-options=branch", False: "-C instrument-coverage"}


def sh(cmd, log, env=None, cwd=None):
    e = dict(os.environ); e.update(env or {})
    with open(log, "a") as f:
        f.write("== " + " ".join(cmd) + "\n"); f.flush()
        return subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT, env=e, cwd=cwd).returncode == 0


def build_c(t):
    src = code_dir(t, "c"); out = f"{work_dir(t)}/build/c"; os.makedirs(out, exist_ok=True)
    log = f"{out}/build.log"; open(log, "w").close()
    c = t["c"]; bad = []
    if c["make_binary"]:
        return build_c_make(t, src, out, log)
    files = [f"{src}/{x}" for x in c["sources"]]
    if c["harness"]:
        files.append(f"{HERE}/harnesses/{t['benchmark']}/{t['program']}/c.c")
    flags = [x.replace("{SRC}", src) for x in c["cflags"]]
    for name, cc, extra, env in C_BUILDS:
        if ONLY and name not in ONLY:
            continue
        if not sh([cc, "-g", "-O0"] + extra + flags + files + c["libs"] + ["-o", f"{out}/{name}"], log, env):
            bad.append(name)
    return bad


def build_c_make(t, src, out, log):
    bad = []; binary = t["c"]["make_binary"]
    for name, cc, extra, env in C_BUILDS:
        if ONLY and name not in ONLY:
            continue
        tree = f"{out}/tree_{name}"
        shutil.rmtree(tree, ignore_errors=True); shutil.copytree(src, tree, symlinks=True)
        subprocess.run(["chmod", "-R", "u+w", tree])
        if not sh(["./configure"], log, {"CC": "clang"}, tree):
            bad.append(name); continue
        mk = open(f"{tree}/{os.path.dirname(binary)}/Makefile".replace("//", "/")).read()
        m = re.search(r"^CFLAGS *= *(.*)$", mk, re.M)
        own = [x for x in (m.group(1).split() if m else []) if not re.fullmatch(r"-(O[0-9s]?|g[0-9]?)", x)]
        fl = " ".join(own + ["-g", "-O0"] + extra)
        mk_args = [f"CC={cc}", f"CFLAGS={fl}", f"LDFLAGS={fl}", "MAKEINFO=true"]
        ok = sh(["make", "-j8"] + mk_args, log, env, tree) or sh(["make"] + mk_args, log, env, tree)
        if ok and os.path.exists(f"{tree}/{binary}"):
            shutil.copy(f"{tree}/{binary}", f"{out}/{name}")
        else:
            bad.append(name)
    return bad


def make_crate(t, impl):
    r = t["rust"][impl]; crate = f"{work_dir(t)}/build/{impl}/crate"
    shutil.rmtree(crate, ignore_errors=True)
    shutil.copytree(code_dir(t, impl), crate, symlinks=True, ignore=shutil.ignore_patterns("target", "fuzz_harness"))
    subprocess.run(["chmod", "-R", "u+w", crate])
    h = f"{HERE}/harnesses/{t['benchmark']}/{t['program']}/{impl}.rs"
    if t["benchmark"] == "CRUST-Bench":
        os.makedirs(f"{crate}/fuzz_harness")
        shutil.copy(h, f"{crate}/fuzz_harness/main.rs")
        shutil.copy(f"{HERE}/harnesses/CRUST-Bench/Cargo.lock", f"{crate}/Cargo.lock")
        if "[workspace]" not in open(f"{crate}/Cargo.toml").read():
            open(f"{crate}/Cargo.toml", "a").write("\n[workspace]\n")
    elif os.path.exists(h):
        os.makedirs(f"{crate}/fuzz_harness")
        shutil.copy(h, f"{crate}/fuzz_harness/fuzz_harness.rs")
        entry = f"{crate}/{r['entry']}"
        rel = os.path.relpath(f"{crate}/fuzz_harness/fuzz_harness.rs", os.path.dirname(entry))
        with open(entry, "a") as f:
            f.write(f'\n#[path = "{rel}"]\nmod fuzz_harness;\n')
    return crate


def build_rust(t, impl):
    r = t["rust"][impl]; out = f"{work_dir(t)}/build/{impl}"; os.makedirs(out, exist_ok=True)
    log = f"{out}/build.log"; open(log, "w").close()
    crate = make_crate(t, impl)
    env = {"CARGO_TERM_COLOR": "never"}
    cfg = f"{crate}/.cargo/config.toml"
    if os.path.exists(cfg) and tomllib:
        env.update({k: v for k, v in tomllib.load(open(cfg, "rb")).get("env", {}).items() if isinstance(v, str)})
    cargo = ["cargo", "+" + r["toolchain"]]
    B = ["--manifest-path", f"{crate}/{r['manifest']}", "--bin", r["bin"]]
    std = ["-Zbuild-std", "--target", TRIPLE]
    x = " " + r["rustflags"] if r["rustflags"] else ""
    builds = [
        ("fuzz", ["afl", "build"] + B, f"-C overflow-checks=off -C debug-assertions=off{x} {r['afl_rustflags']}".strip(),
         {"CARGO_PROFILE_DEV_PANIC": "abort", "AFL_OPT_LEVEL": "0"}, "debug"),
        ("asan", ["build"] + B + std, "-Zsanitizer=address -Zsanitizer-recover=address -C debug-assertions=off -C overflow-checks=off" + x, {}, f"{TRIPLE}/debug"),
        ("checks", ["build"] + B, "-C debug-assertions=on -C overflow-checks=on" + x, {}, "debug"),
        ("msan", ["build"] + B + std, "-Zsanitizer=memory -Zsanitizer-recover=memory -Zsanitizer-memory-track-origins=2 -C debug-assertions=on -C overflow-checks=on" + x,
         {}, f"{TRIPLE}/debug"),
        ("cov", ["build"] + B, COV_FLAGS[r["toolchain"] != "nightly-2023-09-05"] + x, {}, "debug"),
    ]
    bad = []
    for name, cmd, flags, e, sub in builds:
        if ONLY and name not in ONLY:
            continue
        td = f"{out}/target_{name}"
        ok = sh(cargo + cmd + ["--target-dir", td], log, {**env, **e, "RUSTFLAGS": flags})
        if ok and os.path.exists(f"{td}/{sub}/{r['bin']}"):
            shutil.copy(f"{td}/{sub}/{r['bin']}", f"{out}/{name}")
        else:
            bad.append(name)
        shutil.rmtree(td, ignore_errors=True)
    return bad


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: build.py <benchmark> [program]")
    os.makedirs(f"{WORK}/helpers", exist_ok=True)
    for f, cmd in (("fresh_dir", ["clang", "-O2", "-shared", "-fPIC"]), ("keep_backtrace", ["gcc", "-shared", "-fPIC", "-O0"])):
        subprocess.run(cmd + [f"{HERE}/helpers/{f}.c", "-o", f"{WORK}/helpers/{f}.so", "-ldl"], check=True)
    failed = 0
    for t in targets(*sys.argv[1:3]):
        for impl in ["c"] + sorted(t["rust"]):
            if not os.path.isdir(code_dir(t, impl)) or not os.listdir(code_dir(t, impl)):
                print(f"{t['program']} {impl}: no code, run code/fetch_code.sh first"); failed += 1
                continue
            bad = build_c(t) if impl == "c" else build_rust(t, impl)
            print(f"{t['program']} {impl}: " + ("ok" if not bad else "FAILED " + " ".join(bad) + f" (see {work_dir(t)}/build/{impl}/build.log)"), flush=True)
            failed += bool(bad)
    sys.exit(1 if failed else 0)
