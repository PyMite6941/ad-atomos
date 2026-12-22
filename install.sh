#!/usr/bin/env bash
# First-time setup: checks Rust and system libraries, builds Ad Atomos, and adds it
# to your app menu so you can pin it.
#
#   ./install.sh            check everything, build and install
#   ./install.sh --test     also run the test suite
#   ./install.sh --yes      don't ask before installing Rust (Linux/macOS)
#   ./install.sh --no-menu  build only; don't add it to the app menu
#
# On Windows, run it from Git Bash.

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

RUN_TESTS=0
ASSUME_YES=0
MENU=1
for a in "$@"; do
    case "$a" in
        --test) RUN_TESTS=1 ;;
        --yes | -y) ASSUME_YES=1 ;;
        --no-menu) MENU=0 ;;
        -h | --help)
            usage "$ROOT/install.sh"
            exit 0
            ;;
        *) die "unknown option: $a (try --help)" ;;
    esac
done

# ---- 1. Rust --------------------------------------------------------------
if ! find_cargo; then
    if [ "$OS" = windows ]; then
        die "Rust is not installed. Get rustup-init.exe from https://rustup.rs, run it (default options), then reopen Git Bash and run ./install.sh again."
    fi
    say "Rust is not installed. It comes from https://rustup.rs (into ~/.cargo, no admin rights)."
    if [ "$ASSUME_YES" != 1 ]; then
        read -r -p "Install Rust now? [y/N] " ans
        [[ "$ans" =~ ^[Yy] ]] || die "Rust is needed to build Ad Atomos."
    fi
    command -v curl >/dev/null 2>&1 || die "curl is needed to download rustup."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    find_cargo || die "rustup finished but cargo is still not on PATH; open a new terminal and retry."
fi
say "$(rustc --version)"
check_rust_version

# ---- 2. System tools and libraries -------------------------------------------
if [ "$OS" = macos ] && ! xcode-select -p >/dev/null 2>&1; then
    die "Apple's command line tools are needed. Run: xcode-select --install"
fi
# Bevy needs ALSA (audio), udev (gamepads) and Wayland headers on Linux.
if [ "$OS" = linux ]; then
    missing=""
    if command -v pkg-config >/dev/null 2>&1; then
        for lib in alsa libudev wayland-client xkbcommon; do
            pkg-config --exists "$lib" || missing="$missing $lib"
        done
    else
        missing=" pkg-config"
    fi
    command -v cc >/dev/null 2>&1 || missing="$missing cc"
    if [ -n "$missing" ]; then
        warn "missing:$missing"
        if command -v apt-get >/dev/null 2>&1; then
            echo "  sudo apt-get install -y g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev"
        elif command -v dnf >/dev/null 2>&1; then
            echo "  sudo dnf install -y gcc-c++ pkgconf libX11-devel alsa-lib-devel systemd-devel libxkbcommon-devel wayland-devel"
        elif command -v pacman >/dev/null 2>&1; then
            echo "  sudo pacman -S --needed base-devel pkgconf libx11 alsa-lib systemd-libs libxkbcommon wayland"
        else
            echo "  see https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md"
        fi
        die "install the packages above, then run ./install.sh again."
    fi
fi

# ---- 3. Build and install ------------------------------------------------------
build_release
if [ "$RUN_TESTS" = 1 ]; then
    say "Running tests"
    cargo test --release --locked
fi
if [ "$MENU" = 1 ]; then
    install_app
else
    say "Built. Start it with ./run.sh"
fi
