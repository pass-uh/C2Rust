import base64
import glob
import json
import os
import subprocess
import sys
import tarfile

import anthropic

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.dirname(os.path.dirname(HERE))
WORK = os.environ.get("WORK", f"{ART}/runs")
CODE = f"{ART}/code"
MODEL = os.environ.get("MODEL", "claude-opus-5-5")
IMAGE = "c2rust-study-fuzz"
RETRIES = 4
FILES = ["harness_c", "harness_rust", "converter_python"]
KEYS = ["program"] + FILES + ["input_format", "input_end", "entry_calls", "limits"]
OPTIONAL = ["attempt", "changes"]
DRIVERS = {
    "2DPartInt": ["test/functions_spec.c"],
    "geofence": ["tests/test.c"],
    "leftpad": ["tests.c"],
    "libwecan": ["tests/src/tests.c", "test_samples.json"],
    "morton": ["tests/test.c"],
    "murmurhash_c": ["test.c"],
    "NandC": ["tests/test.c"],
}
d64 = base64.b64decode


def read(path):
    return open(path, encoding="utf-8", errors="replace").read()


def prompt_file(name):
    return read(f"{HERE}/prompts/{name}")


def target(benchmark, program):
    for t in json.load(open(f"{ART}/scripts/fuzz/targets.json")):
        if (t["benchmark"], t["program"]) == (benchmark, program):
            return t
    sys.exit(f"no target {benchmark} {program}")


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


def coreutils_tests(u, tests):
    by = {s: sorted(glob.glob(f"{tests}/{s}/*.json")) for s in sorted(os.listdir(tests))}
    total = sum(len(v) for v in by.values())
    order = [(s, by[s][k]) for k in range(max(len(v) for v in by.values())) for s in by if k < len(by[s])]
    lines, size = [], 0
    for script, rec in order:
        line = summary(script, rec)
        if size + len(line) > 45000:
            break
        lines.append(line)
        size += len(line) + 1
    head = f"The kept test scripts of {u}: {', '.join(by)}. They make {total} calls of {u}. " + prompt_file("record_format.txt")
    more = "" if len(lines) == total else f"\n... {total - len(lines)} more calls, which the converter is given.\n"
    return head + "\n".join(lines) + more


def coreutils_parts(t, tests):
    u = t["program"]
    c_code = f"/* {u}.c, the utility's own source; it is built with the gnulib sources of its folder */\n"
    c_code = (c_code + read(f"{CODE}/CoreUtils/{u}/c/{u}.c"))[:100000]
    limit = 60000 // len(t["rust"])
    rust = []
    for name, r in t["rust"].items():
        src = read(f"{CODE}/CoreUtils/{u}/{name}/{r['entry']}")
        cut = "\n/* ... cut */\n" if len(src) > limit else ""
        rust.append(f"/* Rust version {name}: its entry file {r['entry']} (toolchain {r['toolchain']}) */\n" + src[:limit] + cut)
    entry = (f"the utility's own main: in C, main of {u}.c, reached as __real_main through -Wl,--wrap=main; in Rust, "
             "the version's own main, which the Rust start code calls after the harness has set up the run")
    kinds = ("arguments, environment variables, the files the arguments name, standard input and its kind, the kind "
             "of standard output, and the working folder")
    return c_code, "\n".join(rust), coreutils_tests(u, tests), kinds, entry, prompt_file("rules_coreutils.txt")


def crust_parts(t, tests):
    p = t["program"]
    c_code = "/* lib.c */\n" + read(f"{CODE}/CRUST-Bench/{p}/c/lib.c")
    rust = "/* the idiomatic crate, src/lib.rs */\n" + read(f"{CODE}/CRUST-Bench/{p}/sactor/src/lib.rs")
    drivers = "\n".join(f"/* {f} */\n" + read(f"{tests}/{f}") for f in DRIVERS[p])
    flags = ["-g", "-O0"] + [f for f in t["c"]["cflags"] if not f.startswith("-I")] + t["c"]["libs"]
    rules = prompt_file("rules_crust_bench.txt").replace("{CFLAGS}", " ".join(flags))
    entry = "the public functions of the library that the test driver calls"
    return c_code, rust, drivers, "the arguments of the library's functions", entry, rules


def parts(t, tests):
    return coreutils_parts(t, tests) if t["benchmark"] == "CoreUtils" else crust_parts(t, tests)


def write_prompt(t, tests):
    c_code, rust, shown, kinds, entry, rules = parts(t, tests)
    text = prompt_file("write_harness.txt")
    for key, value in (("{PROGRAM}", t["program"]), ("{C_CODE}", c_code), ("{RUST_CODE}", rust), ("{TESTS}", shown),
                       ("{INPUT_KINDS}", kinds), ("{ENTRY}", entry)):
        text = text.replace(key, value)
    return text + rules


def repair_prompt(t, tests, failure, attempt):
    text = prompt_file("repair_harness.txt")
    for key, value in (("{PROGRAM}", t["program"]), ("{ATTEMPT}", str(attempt)), ("{VERSION}", failure["version"]),
                       ("{TEST}", failure["test"]), ("{HARNESS_INPUT}", failure["harness_input"]),
                       ("{WITHOUT}", failure["without"]), ("{WITH}", failure["with"]),
                       ("{PASSING_TESTS}", failure["passing_tests"])):
        text = text.replace(key, value)
    return text + parts(t, tests)[5]


def check(answer, required):
    if not isinstance(answer, dict):
        return ["the answer is not a JSON object"]
    bad = [f"the key {k} is missing" for k in required if k not in answer]
    bad += [f"the key {k} is not one of the keys the answer format states" for k in answer if k not in KEYS + OPTIONAL]
    bad += [f"the key {k} must be a non empty string holding the complete source" for k in FILES
            if k in answer and not (isinstance(answer[k], str) and answer[k].strip())]
    return bad


def parse(body, required):
    if "{" in body and "}" in body:
        body = body[body.index("{"):body.rindex("}") + 1]
    try:
        answer = json.loads(body)
    except ValueError as error:
        return None, [f"the answer is not one JSON object: {error}"]
    return answer, check(answer, required)


def ask(messages, required):
    client = anthropic.Anthropic()
    for _ in range(RETRIES):
        with client.messages.stream(model=MODEL, max_tokens=64000, system=prompt_file("system.txt"),
                                    output_config={"effort": "high"}, messages=messages) as stream:
            reply = stream.get_final_message()
        if reply.stop_reason == "refusal":
            sys.exit("the model declined the request")
        body = "".join(b.text for b in reply.content if b.type == "text").strip()
        answer, bad = parse(body, required)
        if not bad:
            return answer, body
        note = "Your previous answer was not in the format the prompt states:\n" + "".join(f"  - {b}\n" for b in bad)
        note += "Answer again, as one JSON object with exactly the keys the answer format states and nothing else.\n"
        messages = messages + [{"role": "assistant", "content": body or "no answer"}, {"role": "user", "content": note}]
    sys.exit("no answer in the format the prompt states")


def install(t, answer, work):
    folder = f"{ART}/scripts/fuzz/harnesses/{t['benchmark']}/{t['program']}"
    open(f"{folder}/c.c", "w").write(answer["harness_c"])
    for path in glob.glob(f"{folder}/*.rs"):
        open(path, "w").write(answer["harness_rust"])
    open(f"{work}/converter.py", "w").write(answer["converter_python"])
    json.dump(answer, open(f"{work}/answer.json", "w"), indent=1)


def pass_check(t, work):
    if subprocess.run(["docker", "image", "inspect", IMAGE], capture_output=True).returncode:
        subprocess.run(["docker", "build", "-t", IMAGE, f"{ART}/scripts/fuzz"], check=True)
    os.makedirs(f"{WORK}/cargo", exist_ok=True)
    docker = ["docker", "run", "--rm", "--init", "--user", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp",
              "-e", "CARGO_HOME=/work/cargo", "-e", "PYTHONDONTWRITEBYTECODE=1", "-v", f"{ART}:/artifact:ro",
              "-v", f"{WORK}:/work", "-w", "/artifact/scripts/harness"]
    for step, network in (("build", []), ("run", ["--network", "none"])):
        subprocess.run(docker + network + [IMAGE, "python3", "check.py", step, t["benchmark"], t["program"]], check=True)
    return json.load(open(f"{work}/report.json"))


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: generate.py <CoreUtils|CRUST-Bench> <program>")
    t = target(sys.argv[1], sys.argv[2])
    work = f"{WORK}/harness/{t['benchmark']}/{t['program']}"
    tests = f"{work}/tests"
    if not os.path.isdir(tests):
        os.makedirs(work, exist_ok=True)
        if t["benchmark"] == "CoreUtils":
            tarfile.open(f"{HERE}/tests/CoreUtils/{t['program']}.tar.xz").extractall(tests, filter="data")
        else:
            subprocess.run(["cp", "-r", f"{HERE}/tests/CRUST-Bench/{t['program']}", tests], check=True)
    messages = [{"role": "user", "content": write_prompt(t, tests)}]
    answer, body = ask(messages, KEYS)
    attempt, limit = 0, 1
    while True:
        messages.append({"role": "assistant", "content": body})
        json.dump(messages, open(f"{work}/conversation.json", "w"), indent=1)
        install(t, answer, work)
        report = pass_check(t, work)
        limit = max(limit, report["tests"])
        failure = report["failure"]
        print(f"attempt {attempt}: {report['passing']} of {report['tests']} tests pass", flush=True)
        if not failure:
            print("every test passes, the harness is in scripts/fuzz/harnesses and the seeds are in", f"{work}/seeds")
            return
        if attempt == limit:
            sys.exit(f"set aside after {limit} repairs: {failure['test'][:200]}")
        attempt += 1
        messages.append({"role": "user", "content": repair_prompt(t, tests, failure, attempt)})
        new, body = ask(messages, FILES)
        answer = {**answer, **new}


if __name__ == "__main__":
    main()
