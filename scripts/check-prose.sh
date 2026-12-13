#!/bin/sh
# Run from either repository. The website uses the same rules as the guides.
set -eu
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
if [ "$#" -eq 0 ]; then
    # Explicit file arguments (including the website's) stay relative to the caller.
    cd "$root"
    set -- README.md docs/site docs/writing.md docs/dsc-v3-guide.md packaging/endpoint
fi

if command -v vale >/dev/null 2>&1 && [ -z "${CI:-}" ]; then
    bin=vale
else
    work=$(mktemp -d)
    trap 'rm -r "$work"' EXIT
    curl -fsSL --retry 3 -o "$work/vale.tar.gz" https://github.com/vale-cli/vale/releases/download/v3.31.0/vale_3.31.0_Linux_64-bit.tar.gz
    echo "78a1eb4c3ba135e90867cad31d4c3833aa14fb996a1ac1c8c15b1bdadf95c407  $work/vale.tar.gz" | sha256sum -c -
    tar -xzf "$work/vale.tar.gz" -C "$work" vale
    bin="$work/vale"
fi

"$bin" --config="$root/.vale.ini" --no-wrap "$@"
