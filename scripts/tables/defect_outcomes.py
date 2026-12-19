from collections import Counter, defaultdict

from common import read, write

OUTCOMES = ['retained', 'prevented with a panic', 'masked', 'prevented without a panic', 'removed', 'not reached']
SHORT = ['Ret.', 'Panic', 'Mask', 'Check', 'Rem.', 'NR']
GOOD = ('removed', 'prevented without a panic')

causes = {r['c_defect_cause']: r for r in read('c_defect_causes.csv')}
pairs = read('c_defect_outcomes.csv')


def outcome_row(rows):
    c = Counter(p['outcome'] for p in rows)
    row = {s: c[o] for s, o in zip(SHORT, OUTCOMES)}
    row['Total'] = len(rows)
    return row


categories = ['Buffer overflow', 'Use after free or invalid free', 'Uninitialized memory access', 'Memory leak',
              'Integer or other numeric', 'Invalid stack allocation', 'Reachable unreachable point',
              'Null pointer dereference']
table = {}
for cat in categories:
    table[cat] = outcome_row([p for p in pairs if causes[p['c_defect_cause']]['category'] == cat])
table['Total'] = outcome_row(pairs)
write('table_2_outcomes_by_category.json', table)

table = {}
for bench in ['TRACTOR', 'CRUST-Bench', 'CoreUtils', 'PR2', 'RustMap']:
    here = [p for p in pairs if p['benchmark'] == bench]
    c = Counter(p['outcome'] for p in here)
    table[bench] = {'Causes': len(set(p['c_defect_cause'] for p in here)), 'Pairs': len(here),
                    'Ret.': c['retained'], 'Panic': c['prevented with a panic'], 'Mask': c['masked'],
                    'Rem./Check': c['removed'] + c['prevented without a panic'], 'NR': c['not reached']}
write('table_6_outcomes_by_benchmark.json', table)

decisions = [
    ('Retaining raw pointers', 'raw pointer kept', ['retained']),
    ('Bounds-aware indexing or copy', 'bounds aware indexing or copy', ['prevented with a panic']),
    ('Checked arithmetic', 'checked arithmetic', ['prevented with a panic']),
    ('Wrapping or saturating arithmetic', 'wrapping or saturating arithmetic', ['masked']),
    ('Explicit guard', 'explicit guard', ['prevented without a panic']),
    ('Ownership or allocation changes', 'ownership or allocation change', ['removed']),
    ('Variable initialization', 'variable set at declaration', ['removed', 'prevented without a panic']),
]
table = {}
for name, change, outcomes in decisions:
    with_change = [p for p in pairs if change in p['rust_code_change'].split('; ')]
    hit = [p for p in with_change if p['outcome'] in outcomes]
    table[name] = {'Observed outcome': ' or '.join(outcomes), 'Pairs with the outcome': len(hit),
                   'Pairs with the decision': len(with_change)}
write('table_9_decisions_and_outcomes.json', table)

programs_of = defaultdict(set)
for r in read('implementations.csv'):
    if r['benchmark'] == 'TRACTOR':
        programs_of[r['implementation']].add(r['program'])
shared = set.intersection(*programs_of.values())
figure = {'programs translated by all sets': len(shared), 'sets': {}}
for impl in sorted(programs_of):
    here = [p for p in pairs if p['benchmark'] == 'TRACTOR' and p['implementation'] == impl and p['program'] in shared]
    row = outcome_row(here)
    row['Programs with a cause'] = len(set(p['program'] for p in here))
    figure['sets'][impl] = row
write('figure_3_shared_tractor_causes.json', figure)

new_cause = set((r['benchmark'], r['program'], r['implementation']) for r in read('rust_defect_causes.csv'))
patterns = ['Indexed fixed-size arrays', 'Copies longer than the buffer', 'String length or terminator',
            'Allocation size or bound', 'Lifetime or release', 'Signed arithmetic and shifts',
            'Float-to-integer conversions', 'C library result assumptions', 'Not covered by the eight']
by_pattern = defaultdict(list)
for p in pairs:
    by_pattern[causes[p['c_defect_cause']]['c_code_pattern']].append(p)
figure = {}
for pat in patterns:
    here = by_pattern[pat]
    good = [p for p in here if p['outcome'] in GOOD]
    row = {'Causes': len(set(p['c_defect_cause'] for p in here))}
    row.update(outcome_row(here))
    row['Pairs'] = row.pop('Total')
    row['No new cause'] = len([p for p in good if (p['benchmark'], p['program'], p['implementation']) not in new_cause])
    row['Removed or prevented without a panic'] = len(good)
    figure[pat] = row
write('figure_5_code_patterns.json', figure)

by_impl = defaultdict(list)
for p in pairs:
    by_impl[(p['benchmark'], p['program'], p['implementation'])].append(p['outcome'])
clean = set(k for k, v in by_impl.items() if all(o in GOOD for o in v))
clean_no_new = clean - new_cause
deviating = set()
for e in read('executions.csv'):
    if e['setup_deviation'] != 'yes' and e['comparable'] == 'yes' and e['same_output'] == 'no':
        deviating.add((e['benchmark'], e['program'], e['implementation']))

good = [p for p in pairs if p['outcome'] in GOOD]
in_patterns = set(p['c_defect_cause'] for pat in patterns[:-1] for p in by_pattern[pat])
arithmetic = by_pattern['Signed arithmetic and shifts'] + by_pattern['Float-to-integer conversions']
write('text_numbers_defect_outcomes.json', {
    'C defect causes': len(causes),
    'pairs': len(pairs),
    'pairs removed or prevented without a panic': len(good),
    'percent of pairs removed or prevented without a panic': round(100 * len(good) / len(pairs), 1),
    'causes in the eight C code patterns': len(in_patterns),
    'pairs of the two arithmetic patterns': len(arithmetic),
    'of these, removed or prevented without a panic': len([p for p in arithmetic if p['outcome'] in GOOD]),
    'implementations that remove or prevent every C cause without a panic': len(clean),
    'of these, with no introduced defect cause': len(clean_no_new),
    'of these, deviating on a comparable input': len(clean_no_new & deviating),
    'of these, matching C on all comparable inputs': len(clean_no_new - deviating),
})
