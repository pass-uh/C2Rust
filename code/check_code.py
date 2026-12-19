import csv, hashlib, os, sys
from collections import defaultdict

here = os.path.dirname(os.path.abspath(__file__))

expected = defaultdict(dict)
for r in csv.DictReader(open(os.path.join(here, "code_files.csv"))):
    expected[(r["benchmark"], r["program"], r["implementation"])][r["file"]] = r["sha256"]

total = {"same": 0, "different": 0, "missing": 0}
out = open(os.path.join(here, "code_check.csv"), "w")
out.write("benchmark,program,implementation,same,different,missing,examples\n")
for key in sorted(expected):
    folder = os.path.join(here, *key)
    n = {"same": 0, "different": 0, "missing": 0}
    examples = []
    for name, sha in expected[key].items():
        p = os.path.join(folder, name)
        if not os.path.isfile(p):
            files = os.listdir(folder) if os.path.isdir(folder) else []
            if len(files) == 1 and hashlib.sha256(open(os.path.join(folder, files[0]), "rb").read()).hexdigest() == sha:
                n["same"] += 1
                continue
            n["missing"] += 1
            examples.append(name)
            continue
        h = hashlib.sha256(open(p, "rb").read()).hexdigest()
        if h == sha:
            n["same"] += 1
        else:
            n["different"] += 1
            examples.append(name)
    for k in n:
        total[k] += n[k]
    out.write("%s,%s,%s,%d,%d,%d,%s\n" % (key[0], key[1], key[2], n["same"], n["different"], n["missing"], " ".join(examples[:5])))
out.close()
print(len(expected), "implementations", total)
print("details in code_check.csv")
