#!/usr/bin/env bash
# Start Ad Atomos from source (builds first if anything changed).
#
#   ./run.sh                                      start the app
#   ./run.sh --dev                                debug build
#   ./run.sh --screenshot shot.png --view dna     options are passed to the app

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

case "${1:-}" in
    -h | --help)
        usage "$ROOT/run.sh"
        exit 0
        ;;
esac
find_cargo || die "Rust is not installed; run ./install.sh first."
if [ "${1:-}" = --dev ]; then
    shift
    exec cargo run --locked -- "$@"
fi
exec cargo run --release --locked -- "$@"
