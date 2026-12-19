import csv
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
RESULTS = os.path.join(HERE, '..', '..', 'results')
OUTPUT = os.path.join(HERE, '..', '..', 'output')


def read(name):
    with open(os.path.join(RESULTS, name), newline='') as f:
        return list(csv.DictReader(f))


def write(name, data):
    os.makedirs(OUTPUT, exist_ok=True)
    with open(os.path.join(OUTPUT, name), 'w') as f:
        json.dump(data, f, indent=2)
        f.write('\n')
    print('wrote output/' + name)
