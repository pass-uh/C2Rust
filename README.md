# What Passing Tests Fail to Reveal About Automated C-to-Rust Translation

## Reproduce the results

You only need Python 3. Run the following commands from the repository root.

```
python3 scripts/tables/defect_outcomes.py      # Tables II, VI, IX and Figures 3, 5
python3 scripts/tables/introduced_defects.py   # Tables III and V
python3 scripts/tables/relationships.py        # Figure 4
python3 scripts/tables/deviations.py           # Tables VII and VIII
python3 scripts/tables/coverage.py             # Branch coverage
```

The scripts read our data and manual classifications from `results/` and write the numbers used in the paper to `output/` as JSON files.

## Run the experiments

Skip this section if you only want to reproduce the numbers above.

You need Docker on Linux (x86-64), and `git`, `curl`, `unzip` and `lzip`. First, download the source files. We do not redistribute them.

```
bash code/fetch_code.sh
```

To measure coverage for `leftpad` using the inputs in `inputs/`, run

```
bash scripts/fuzz/coverage.sh CRUST-Bench leftpad
```

To fuzz `001_perlin_noise` and replay the inputs on C and Rust, run

```
bash scripts/fuzz/run.sh TRACTOR 001_perlin_noise
```

Omit the program name to run the whole benchmark. Both scripts accept `TRACTOR`, `CRUST-Bench`, `CoreUtils`, `PR2` and `RustMap`.

Each fuzzing campaign runs for one hour by default. New runs write to `runs/<benchmark>/results/` and may produce different results. We classified the causes and outcomes manually.

## Generate the harnesses

Skip this section unless you want new harnesses. CoreUtils and CRUST-Bench programs are fuzzed through the harnesses in `scripts/fuzz/harnesses/`. A language model wrote them from the prompts in `scripts/harness/prompts/`. To generate one again, you need Docker, the `anthropic` Python package and an API key.

```
export ANTHROPIC_API_KEY=<your key>
python3 scripts/harness/generate.py CRUST-Bench leftpad
```

The script asks the model for the harness, runs every test of the program directly and through the harness, and asks for a repair when a test fails. See `scripts/harness/README.md` for details.
