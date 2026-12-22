#!/usr/bin/env bash
# Pull the latest Ad Atomos from git, rebuild and reinstall.
#
#   ./update.sh             fast-forward the current branch, then rebuild
#   ./update.sh --rust      also update the Rust toolchain (rustup update)
#   ./update.sh --test      also run the test suite
#
# Your saved environments and settings live outside this folder and are never touched.

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

UPDATE_RUST=0
RUN_TESTS=0
for a in "$@"; do
    case "$a" in
        --rust) UPDATE_RUST=1 ;;
        --test) RUN_TESTS=1 ;;
        -h | --help)
            usage "$ROOT/update.sh"
            exit 0
            ;;
        *) die "unknown option: $a (try --help)" ;;
    esac
done

find_cargo || die "Rust is not installed; run ./install.sh first."
command -v git >/dev/null 2>&1 || die "git is not installed."
[ "$UPDATE_RUST" = 1 ] && rustup update stable
check_rust_version

# Refuse to pull over uncommitted changes rather than risk them.
if ! git diff --quiet HEAD; then
    git status --short
    die "you have uncommitted changes (above). Commit or stash them, then try again."
fi
branch="$(git rev-parse --abbrev-ref HEAD)"
git rev-parse --abbrev-ref '@{u}' >/dev/null 2>&1 ||
    die "branch '$branch' has no upstream (set one with: git push -u origin $branch)."

say "Fetching updates for '$branch'"
git fetch --quiet
git merge --ff-only '@{u}' ||
    die "your branch and the remote have diverged; merge by hand, then try again."

build_release
if [ "$RUN_TESTS" = 1 ]; then
    cargo test --release --locked
fi
install_app
