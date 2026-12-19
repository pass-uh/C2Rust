#!/bin/bash

set -e
cd "$(dirname "$0")"
mkdir -p upstream
cd upstream

clone_at() {
    url=$1
    commit=$2
    dir=$(basename "$url")
    if [ ! -d "$dir" ]; then
        git clone -q "$url" "$dir"
    fi
    git -C "$dir" checkout -q "$commit"
    echo "$dir at $commit"
}

download() {
    url=$1
    sum=$2
    f=$(basename "$url")
    if [ ! -f "$f" ]; then
        curl -sSL --fail -o "$f" "$url"
    fi
    echo "$sum  $f" | sha256sum -c -
    case "$f" in
        *.zip) unzip -q -o "$f" || [ $? -eq 1 ] ;;
        *.lz)  lzip -dc "$f" | tar x ;;
        *)     tar xf "$f" ;;
    esac
}

clone_at https://github.com/UW-HARVEST/harvest-agentic-translate-results 38352c21068c8ebcf58457ee246cd97feefeea86
clone_at https://github.com/qsdrqs/CRUST-bench 69970f9c9a583290f943145eada5e8948b1b91ff
clone_at https://github.com/bhcsayx/PR2 0b2b076df05a274c3d6ec8c8099158679d303e57
clone_at https://github.com/Cxm211/RustMap cb1df95fb9f4950f0ae1a43863c0051ff991891d

download https://zenodo.org/records/22772304/files/code_translation-main.zip aab6c584a9885e2a068e6ccadb97d690ed26b74685ff81d3157669c89a238c6f
download https://zenodo.org/records/17102786/files/supplimentary_materials.zip 0aac7a4604560cab122c2743fe6bf564749e73811d378b827cc6029a7baf656f

download https://ftp.gnu.org/gnu/cflow/cflow-1.7.tar.gz 4b2530377ad0e171d47c36948d75b7f5b045ab1e8caf842861fca69469ef745d
download https://ftp.gnu.org/gnu/ed/ed-1.19.tar.lz ce2f2e5c424790aa96d09dacb93d9bbfdc0b7eb6249c9cb7538452e8ec77cd48
download https://ftp.gnu.org/gnu/indent/indent-2.2.13.tar.gz 9e64634fc4ce6797b204bcb8897ce14fdd0ab48ca57696f78767c59cae578095
download https://ftp.gnu.org/gnu/mcsim/mcsim-6.2.0.tar.gz c6a3a685dfb9a6f0e99760f2628a91cf40798f6f05d4577e49fade9d80664f7e
download https://ftp.gnu.org/gnu/units/units-2.22.tar.gz 5d13e1207721fe7726d906ba1d92dc0eddaa9fc26759ed22e3b8d1a793125848
download https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz ab5a03176ee106d3f0fa90e381da478ddae405918153cca248e682cd0c4a2269

cd ..
python3 place_code.py
python3 check_code.py
