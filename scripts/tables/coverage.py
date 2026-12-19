from common import read, write

rows = read('coverage.csv')


def mean(values):
    return round(sum(values) / len(values), 1)


table = {}
for b in ['TRACTOR', 'CRUST-Bench', 'CoreUtils', 'PR2', 'RustMap']:
    table[b] = {}
    for side in ['C', 'Rust']:
        here = [r for r in rows if r['benchmark'] == b and (r['implementation'] == 'C') == (side == 'C')
                and r['branch_pct_all'] != '']
        if here:
            table[b][side] = {'Programs or implementations with a branch': len(here),
                              'Branch coverage of the tests (%)': mean([float(r['branch_pct_tests']) for r in here]),
                              'Branch coverage of all inputs (%)': mean([float(r['branch_pct_all']) for r in here])}
write('coverage_by_benchmark.json', table)
