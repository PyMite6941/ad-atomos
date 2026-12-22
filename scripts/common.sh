# Shared by install.sh, update.sh, run.sh and the packaging scripts. Not meant to
# be run directly. Works with the old bash 3.2 that ships with macOS.
#
# Sets:
#   ROOT              the project folder (where Cargo.toml is)
#   OS                windows | linux | macos | other

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) OS=windows ;;
    Linux*) OS=linux ;;
    Darwin*) OS=macos ;;
    *) OS=other ;; # BSD and friends: builds, and uses the Linux-style menu entry
esac

# Minimum Rust (Cargo.toml's rust-version).
MIN_RUST_MINOR="$(sed -n 's/^rust-version = "1\.\([0-9]*\).*/\1/p' Cargo.toml)"

say() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*" >&2; }
die() {
    printf '\033[1;31merror:\033[0m %s\n' "$*" >&2
    exit 1
}

# Print the comment block at the top of a script.
usage() { awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$1"; }

# Make cargo visible in this shell if rustup installed it but PATH wasn't reloaded.
find_cargo() {
    if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
    fi
    command -v cargo >/dev/null 2>&1
}

check_rust_version() {
    local minor
    minor="$(rustc --version | sed -E 's/^rustc 1\.([0-9]+).*/\1/')"
    if [ "$minor" -lt "$MIN_RUST_MINOR" ] 2>/dev/null; then
        die "Rust 1.$minor is too old (need 1.$MIN_RUST_MINOR+). Run: rustup update"
    fi
}

# The release program, wherever cargo is configured to put it.
release_exe() {
    local dir
    dir="$(cargo metadata --format-version 1 --no-deps --locked |
        sed -E 's/.*"target_directory":"([^"]*)".*/\1/; s/\\\\/\//g')"
    if [ "$OS" = windows ]; then
        printf '%s/release/ad-atomos.exe\n' "$dir"
    else
        printf '%s/release/ad-atomos\n' "$dir"
    fi
}

app_version() { sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1; }

build_release() {
    say "Building (the first build takes a long time; later ones are quick)"
    cargo build --release --locked
}

# Copy the built app to where this system keeps programs and add it to the app menu.
install_app() {
    local exe
    exe="$(release_exe)"
    case "$OS" in
        windows)
            local dir
            dir="$(cygpath -u "$LOCALAPPDATA")/Programs/Ad Atomos"
            mkdir -p "$dir"
            cp "$exe" "$dir/ad-atomos.exe" ||
                die "could not replace $dir/ad-atomos.exe. If Ad Atomos is open, close it and try again."
            AD_ATOMOS_EXE="$(cygpath -w "$dir/ad-atomos.exe")" \
                powershell.exe -NoProfile -ExecutionPolicy Bypass -Command '
                    $ErrorActionPreference = "Stop"
                    $menu = [Environment]::GetFolderPath("Programs")
                    $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$menu\Ad Atomos.lnk")
                    $link.TargetPath = $env:AD_ATOMOS_EXE
                    $link.WorkingDirectory = Split-Path $env:AD_ATOMOS_EXE
                    $link.Description = "Microscopic simulation workbench"
                    $link.Save()'
            say "Installed. To pin it: open Start, type Ad Atomos, right-click it, choose Pin to taskbar."
            ;;
        macos)
            mkdir -p "$HOME/Applications"
            bash packaging/macos/make-app.sh "$exe" "$HOME/Applications"
            say "Installed. To pin it: open Ad Atomos from ~/Applications, right-click its Dock icon, choose Options > Keep in Dock."
            ;;
        *)
            bash packaging/linux/install.sh "$exe"
            ;;
    esac
}
