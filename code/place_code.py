import csv
import os
import shutil


here = os.path.dirname(os.path.abspath(__file__))
upstream = os.path.join(here, 'upstream')


def copy_missing(src, dst):
    n = 0
    for root, dirs, files in os.walk(src):
        dirs[:] = [d for d in dirs if d not in ('target', '.git')]
        rel = os.path.relpath(root, src)
        for name in files:
            out = os.path.join(dst, rel, name)
            if os.path.exists(out):
                continue
            os.makedirs(os.path.dirname(out), exist_ok=True)
            shutil.copy2(os.path.join(root, name), out, follow_symlinks=False)
            n += 1
    return n


copied = 0
missing = []
with open(os.path.join(here, 'sources.csv')) as f:
    for row in csv.DictReader(f):
        dst = os.path.join(here, row['benchmark'], row['program'], row['implementation'])

        path = row['path_in_source'].split(' with ')[0]
        if 'github.com' in row['source']:
            src = os.path.join(upstream, os.path.basename(row['source']), path)
        else:
            src = os.path.join(upstream, path)

        if os.path.isdir(src):
            copied += copy_missing(src, dst)
        elif os.path.isfile(src):
            if not os.path.isdir(dst):
                os.makedirs(dst)
                shutil.copy(src, dst)
                copied += 1
        else:
            missing.append(src)

print('files copied:', copied)
for m in missing:
    print('not found:', m)
