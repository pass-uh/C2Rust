from collections import defaultdict

from common import read, write

causes = read('rust_defect_causes.csv')
impls = read('implementations.csv')

groups = ['Memory safety', 'Memory management', 'Numeric', 'Other defects']
categories = ['Buffer overflow', 'Double free or invalid free', 'Uninitialized memory access', 'Use after free',
              'Memory leak', 'Integer overflow', 'Division by zero', 'Incorrect error handling',
              'Incorrect input parsing', 'Violated unsafe precondition', 'Incorrect conditions and logic',
              'Prevented out-of-bounds index']


def summary(rows):
    auto = len([r for r in rows if r['origin'] == 'introduced'])
    panic = len([r for r in rows if r['detected_by'] == 'panic'])
    return {'Auto.': auto, 'uutils': len(rows) - auto, 'Panic': panic, 'Report': len(rows) - panic,
            'Prog.': len(set((r['benchmark'], r['program']) for r in rows)),
            'Sets': len(set(r['implementation'] for r in rows)), 'Causes': len(rows)}


table = {}
for g in groups:
    name = 'Other' if g == 'Other defects' else g
    table[name] = {}
    for cat in categories:
        rows = [r for r in causes if r['group'] == g and r['category'] == cat]
        if rows:
            table[name][cat] = summary(rows)
table['Total'] = summary(causes)
write('table_5_introduced_defects.json', table)

evaluated = defaultdict(int)
for r in impls:
    evaluated[(r['benchmark'], r['implementation'])] += 1
n_causes = defaultdict(int)
affected = defaultdict(set)
for r in causes:
    n_causes[(r['benchmark'], r['implementation'])] += 1
    affected[(r['benchmark'], r['implementation'])].add(r['program'])
runs = defaultdict(int)
reported = defaultdict(int)
for e in read('executions.csv'):
    if e['input_source'] == 'fuzzing' and e['comparable'] == 'yes' and e['setup_deviation'] != 'yes':
        key = (e['benchmark'], e['implementation'])
        runs[key] += 1
        if e['rust_defect_causes'] != '':
            reported[key] += 1

table = defaultdict(dict)
for s in read('translation_selection.csv'):
    key = (s['benchmark'], s['implementation'])
    share = 100 * reported[key] / runs[key]
    table[s['benchmark']][s['implementation']] = {
        'Pub.': int(s['published']), 'Built': int(s['built']), 'Passed': int(s['passed']), 'Eval.': evaluated[key],
        'Causes': n_causes[key], 'Affected': len(affected[key]),
        'Share (%)': '<0.1' if 0 < share < 0.05 else round(share, 1)}
write('table_3_translations.json', table)

intro = [r for r in causes if r['origin'] == 'introduced']
memory = [r for r in intro if r['group'] in ('Memory safety', 'Memory management')]
context = defaultdict(int)
for r in memory:
    context[r['code_context']] += 1
programs = set((r['benchmark'], r['program']) for r in impls)
sizes = sorted(int(r['lines_of_c']) for r in read('program_sizes.csv'))
large = [n for n in sizes if n >= 3000]
write('text_numbers_introduced_defects.json', {
    'C programs': len(programs),
    'Rust implementations': len(impls),
    'automated translations': len([r for r in impls if r['kind'] == 'automated']),
    'Rust implementations of TRACTOR': len([r for r in impls if r['benchmark'] == 'TRACTOR']),
    'fuzzing campaigns': len(programs) + len(impls),
    'defect causes introduced by automated translations': len(intro),
    'of these, memory safety': len([r for r in intro if r['group'] == 'Memory safety']),
    'of these, memory leaks': len([r for r in intro if r['category'] == 'Memory leak']),
    'introduced memory safety and memory management causes': len(memory),
    'of these, in C2SaferRust or PR2': len([r for r in memory if r['implementation'] in ('C2SaferRust', 'PR2')]),
    'of these, by code context': dict(context),
    'defect causes of uutils absent from C': len(causes) - len(intro),
    'C programs with fewer than 3,000 lines': len(sizes) - len(large),
    'lines of the other programs, smallest': large[0],
    'lines of the other programs, largest': large[-1],
    'C programs with a counted C defect cause': len(set((r['benchmark'], r['program']) for r in read('c_defect_causes.csv'))),
})
