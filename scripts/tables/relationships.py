from collections import Counter, defaultdict

from common import read, write

NAMES = {'A': 'no identified defect on either side',
         'B': 'Rust defect, no identified C defect',
         'C': 'C defect absent in Rust',
         'D': 'same C defect in Rust',
         'E': 'different or additional Rust defect'}


def relationship(e):
    c_defect = e['c_defect_causes'] != ''
    new_rust_defect = e['rust_defect_not_in_c'] == 'yes'
    if not c_defect:
        return 'B' if new_rust_defect else 'A'
    if new_rust_defect:
        return 'E'
    if e['c_defect_in_rust'] == 'yes':
        return 'D'
    return 'C'


executions = read('executions.csv')
kind = {(r['benchmark'], r['program'], r['implementation']): r['kind'] for r in read('implementations.csv')}

setup = [e for e in executions if e['setup_deviation'] == 'yes']
rest = [e for e in executions if e['setup_deviation'] != 'yes']
kept = [e for e in rest if e['comparable'] in ('yes', 'no, C defect')]
excluded = Counter(e['comparable'] for e in rest if e['comparable'] not in ('yes', 'no, C defect'))

count = Counter((relationship(e), e['same_output']) for e in kept)
figure = {}
for k in 'ABCDE':
    same, differ = count[k, 'yes'], count[k, 'no']
    figure[k] = {'Relationship': NAMES[k], 'Matches C': same, 'Differs from C': differ, 'Executions': same + differ,
                 'Differs (%)': round(100 * differ / (same + differ), 1)}
figure['Total'] = {'Executions': len(kept)}
write('figure_4_relationships.json', figure)

inputs = defaultdict(set)
for e in executions:
    inputs[e['benchmark']].add((e['program'], e['input']))
total = Counter(relationship(e) for e in kept)
by_kind = Counter(kind[e['benchmark'], e['program'], e['implementation']] for e in kept)
b_match = [e for e in kept if relationship(e) == 'B' and e['same_output'] == 'yes']
only_source = [e for e in kept if e['source_analysis_only'] == 'yes' and e['comparable'] == 'yes']
other = [e for e in kept if e['same_output'] == 'no' and e['c_defect_causes'] == ''
         and 'Other defects' in e['rust_defect_group']]

comparable = [e for e in rest if e['comparable'] == 'yes']
deviating = [e for e in comparable if e['same_output'] == 'no']
fuzz = [e for e in comparable if e['input_source'] == 'fuzzing']
fuzz_reported = [e for e in fuzz if e['rust_runtime_report'] == 'yes']
seen = defaultdict(set)
for e in fuzz:
    for c in e['rust_defect_causes'].split('; '):
        if c:
            seen[c].add(e['same_output'])
rustmap = [e for e in kept if e['benchmark'] == 'RustMap']

write('text_numbers_relationships.json', {
    'inputs': {b: len(inputs[b]) for b in ['TRACTOR', 'CRUST-Bench', 'CoreUtils', 'PR2', 'RustMap']},
    'executions': len(executions),
    'executions affected solely by our setup': len(setup),
    'other excluded executions': sum(excluded.values()),
    'excluded, C excluded diagnostic and no counted C defect': excluded['no, C excluded diagnostic'],
    'excluded, C terminates abnormally or reaches the time limit': excluded['no, C time limit'] + excluded['no, C signal'],
    'excluded, repeated executions differ': excluded['no, C differs when repeated'] + excluded['no, Rust differs when repeated'],
    'executions in the five relationships': len(kept),
    'of these, automated translations': by_kind['automated'],
    'of these, uutils': by_kind['human-written'],
    'comparable executions (A and B)': total['A'] + total['B'],
    'executions with an identified C defect (C, D and E)': total['C'] + total['D'] + total['E'],
    'executions of B that match C': len(b_match),
    'of these, uutils': len([e for e in b_match if e['implementation'] == 'uutils']),
    'comparable executions with a Rust defect only source code analysis establishes': len(only_source),
    'differing executions, no C defect, Rust defect of the other defects category': len(other),
    'deviating comparable executions': len(deviating),
    'of these, without a runtime report': len([e for e in deviating if e['rust_runtime_report'] == 'no']),
    'deviating executions of the slice of length SIZE_MAX in quotearg':
        len([e for e in deviating if e['deviation_cause'] == 'CoreUtils-C2SaferRust-quotearg-slice']),
    'deviating executions of the closed standard descriptors with no runtime report':
        len([e for e in deviating if e['deviation_cause'] == 'CoreUtils-closed-stream' and e['rust_runtime_report'] == 'no']),
    'comparable executions on fuzzing inputs': len(fuzz),
    'of these, deviating': len([e for e in fuzz if e['same_output'] == 'no']),
    'of these, with a runtime report': len(fuzz_reported),
    'of these reports, matching C': len([e for e in fuzz_reported if e['same_output'] == 'yes']),
    'causes reported on these executions': len(seen),
    'causes never on a deviating execution': sorted(c for c in seen if seen[c] == {'yes'}),
    'RustMap executions': len(rustmap),
    'RustMap executions matching C': len([e for e in rustmap if e['same_output'] == 'yes']),
})
