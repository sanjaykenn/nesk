#!/bin/sh
# Downloads the ROMs listed in roms.sha256 into tests/roms and verifies them.
set -eu

COMMIT=95d8f621ae55cee0d09b91519a8989ae0e64753b
URL="https://raw.githubusercontent.com/christopherpow/nes-test-roms/$COMMIT"

cd "$(dirname "$0")"
mkdir -p roms

while read -r hash path; do
    if echo "$hash  roms/$path" | sha256sum --check --status 2>/dev/null; then
        continue
    fi

    echo "Downloading $path"
    mkdir -p "roms/$(dirname "$path")"
    curl --fail --silent --show-error --location --retry 3 --output "roms/$path" "$URL/$path"
done < roms.sha256

cd roms
sha256sum --check --quiet ../roms.sha256
echo "All test ROMs are up to date"
