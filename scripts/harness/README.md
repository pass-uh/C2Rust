# Generate the harnesses

CoreUtils and CRUST-Bench programs are fuzzed through a harness. A language model wrote each harness. The harnesses we used are in `scripts/fuzz/harnesses/`. Skip this folder unless you want to generate new ones.

You need Docker, Python 3, the `anthropic` package and an API key. Run the following commands from the repository root.

```
pip install anthropic
export ANTHROPIC_API_KEY=<your key>
bash code/fetch_code.sh
python3 scripts/harness/generate.py CRUST-Bench leftpad
```

The benchmark is `CoreUtils` or `CRUST-Bench`. The model is `claude-opus-5-5`.

The script works in four steps.

1. It fills `prompts/write_harness.txt` with the C code, the Rust code and the tests of the program, and sends it to the model. The model returns a C harness, a Rust harness and a converter as one JSON object.
2. It builds C and Rust with the harness in Docker. The converter turns each test into one harness input.
3. It runs each test directly and through the harness, and compares standard output, exit status and written files. On CRUST-Bench, the C harness must print every value the test asserts, and the Rust harness must print the same lines with the same exit status.
4. When a test fails, it sends `prompts/repair_harness.txt` with the failing test in the same conversation and goes back to step 2. It repairs at most once per test. It stops when every test agrees.

The script writes the harness to `scripts/fuzz/harnesses/<benchmark>/<program>/` and replaces ours. The converter, the seeds, the conversation and the report of the last check go to `runs/harness/<benchmark>/<program>/`.

## Files

- `generate.py` sends the prompts and repeats the repair.
- `check.py` builds the harness and runs the tests. It runs inside Docker.
- `prompts/write_harness.txt` asks for the C harness, the Rust harness and the converter.
- `prompts/repair_harness.txt` asks for a fix after a failed test.
- `prompts/rules_coreutils.txt` and `prompts/rules_crust_bench.txt` hold the rules of each benchmark.
- `prompts/record_format.txt` describes a recorded test call.
- `prompts/system.txt` is the system prompt.
- `tests/CoreUtils/` holds the recorded calls of the kept test scripts of each program.
- `tests/CRUST-Bench/` holds the test driver of each program.

A new run can give a different harness with a different input format. The inputs in `inputs/` and the seeds in `scripts/fuzz/seeds.tar.xz` fit only our harnesses. Fuzz a new harness with the seeds in `runs/harness/<benchmark>/<program>/seeds/`.
