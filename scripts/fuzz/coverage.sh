#!/bin/bash
set -u
here=$(cd "$(dirname "$0")" && pwd)
art=$(cd "$here/../.." && pwd)
B=${1:?usage: ./coverage.sh <benchmark> [program]}
P=${2:-}
WORK=${WORK:-$art/runs}
IMG=c2rust-study-fuzz

if [ ! -d "$art/code/$B" ]; then
    echo "no code for $B, run: bash code/fetch_code.sh"; exit 1
fi
docker image inspect $IMG > /dev/null 2>&1 || docker build -t $IMG "$here" || exit 1
mkdir -p "$WORK/cargo"

run="docker run --rm --init --user $(id -u):$(id -g) -e HOME=/tmp -e CARGO_HOME=/work/cargo -e PYTHONDONTWRITEBYTECODE=1
     -e WORKERS -v $art:/artifact:ro -v $WORK:/work
     --tmpfs /tmp:rw,exec,size=8g --shm-size 1g --ulimit core=0 -w /artifact/scripts/fuzz"
offline="--network none --pids-limit 4096 --memory 32g"

echo "== coverage build"
$run -e BUILDS=cov $IMG python3 build.py $B $P
echo "== coverage"
$run $offline $IMG python3 coverage.py $B $P || exit 1
echo "results are in $WORK/$B/results/coverage.csv"
