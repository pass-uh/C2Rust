from collections import Counter

from common import read, write

causes = {r['deviation_cause']: r for r in read('deviation_causes.csv')}
runs = Counter()
comparable = Counter()
for e in read('executions.csv'):
    if e['comparable'] == 'yes' and e['setup_deviation'] != 'yes':
        comparable[e['benchmark']] += 1
        if e['deviation_cause']:
            runs[e['deviation_cause']] += 1
counted = [c for c in runs if causes[c]['classification'] in ('semantic defect', 'discrepancy')]

decisions = ['Input interpretation', 'Data representation and interfaces', 'Error handling', 'Numeric semantics',
             'Control flow and state', 'Ownership and resources', 'Memory access representation',
             'Runtime and system interaction']
table = {}
for d in decisions + ['Total']:
    here = [c for c in counted if d == 'Total' or causes[c]['translation_decision'] == d]
    table[d] = {'Causes': len(here), 'Dev. runs': sum(runs[c] for c in here),
                'Disc.': len([c for c in here if causes[c]['classification'] == 'discrepancy']),
                'Bench.': len(set(causes[c]['benchmark'] for c in here))}
write('table_7_deviations_by_decision.json', table)

table = {}
for b in ['CoreUtils', 'TRACTOR', 'CRUST-Bench', 'PR2', 'RustMap']:
    here = [c for c in counted if causes[c]['benchmark'] == b]
    table[b] = {'Deviation causes': len(here), 'Deviating executions': sum(runs[c] for c in here),
                'Comparable executions': comparable[b]}
write('table_8_deviations_by_benchmark.json', table)

not_counted = [c for c in runs if c not in counted]
write('text_numbers_deviations.json', {
    'comparable executions': sum(comparable.values()),
    'deviating comparable executions': sum(runs[c] for c in counted) + sum(runs[c] for c in not_counted),
    'excluded from the classification': {c: {'classification': causes[c]['classification'], 'executions': runs[c]}
                                         for c in not_counted},
    'classified deviating executions': sum(runs[c] for c in counted),
    'classified causes': len(counted),
    'of these, semantic defects': len([c for c in counted if causes[c]['classification'] == 'semantic defect']),
    'of these, discrepancies': len([c for c in counted if causes[c]['classification'] == 'discrepancy']),
})
