#!/usr/bin/env bash
set -euo pipefail

# Kanade-Extended installer for Arch / CachyOS + Niri

SHELL_ONLY=0
INSTALL_OPTIONAL=0

for arg in "$@"; do
    case "$arg" in
        --shell-only) SHELL_ONLY=1 ;;
        --optional)   INSTALL_OPTIONAL=1 ;;
        -h|--help)
            cat <<'EOF'
Usage: ./scripts/install.sh [--shell-only] [--optional]

Options:
  --shell-only   Install only Kanade-Extended build dependencies and shell
  --optional     Also install and enable Bluetooth, UPower, Power Profiles, wlsunset, Matugen, and awww
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"

if ! command -v pacman >/dev/null 2>&1; then
    echo "Error: pacman not found. Kanade-Extended targets Arch / CachyOS." >&2
    exit 1
fi

CORE_PKGS=(
    rust base-devel pkgconf wayland libxkbcommon fontconfig freetype2
    expat vulkan-icd-loader libpulse pam
)

if [[ "$SHELL_ONLY" -eq 0 ]]; then
    CORE_PKGS+=(niri pipewire wl-clipboard networkmanager)
fi

OPTIONAL_PKGS=(bluez upower power-profiles-daemon wlsunset matugen awww)

echo "==> Installing required packages..."
sudo pacman -S --needed --noconfirm "${CORE_PKGS[@]}"

if [[ "$INSTALL_OPTIONAL" -eq 1 ]]; then
    echo "==> Installing optional control packages..."
    sudo pacman -S --needed --noconfirm "${OPTIONAL_PKGS[@]}"
    sudo systemctl enable --now bluetooth.service upower.service power-profiles-daemon.service || true
fi

echo "==> Checking for conflicting notification daemons..."
for daemon in mako dunst swaync; do
    if systemctl --user is-active --quiet "${daemon}.service" 2>/dev/null; then
        echo "Warning: disabling conflicting ${daemon}.service (Kanade owns org.freedesktop.Notifications)"
        systemctl --user disable --now "${daemon}.service" || true
    elif pgrep -x "$daemon" >/dev/null 2>&1; then
        echo "Warning: stopping running ${daemon} process..."
        pkill -x "$daemon" || true
    fi
done

echo "==> Building and installing Kanade-Extended to ~/.cargo/bin/kanade..."
cargo install --locked --root "$HOME/.cargo" --path "$REPO_ROOT"

mkdir -p "$HOME/.config/systemd/user"
cp "$REPO_ROOT/dist/kanade.service" "$HOME/.config/systemd/user/kanade.service"
systemctl --user daemon-reload
systemctl --user enable --now kanade.service

mkdir -p "$HOME/.config/kanade"
if [[ ! -f "$HOME/.config/kanade/config.toml" ]]; then
    cat > "$HOME/.config/kanade/config.toml" <<'EOF'
clock = "24h"
reduced_motion = false

[shell]
mode = "separate"

[appearance]
tone = "dark"
finish = "tinted-solid"
motion = "smooth"

[island]
edge = "top"
align = "center"
autohide = false
reserve = true
wheel = true
device_events = true

[rest]
clock = true
battery = true

[launcher]
actions = true
commands = true
style = "island"

[wallpaper]
moving = false
EOF
    echo "==> Wrote default ~/.config/kanade/config.toml"
fi

if [[ -f "$HOME/.config/niri/config.kdl" ]]; then
    BACKUP="$HOME/.config/niri/config.kdl.bak.$(date +%Y%m%d-%H%M%S)"
    cp "$HOME/.config/niri/config.kdl" "$BACKUP"
    echo "==> Backed up existing Niri config to $BACKUP (left untouched; see docs/niri-setup.md for keybinds)"
fi

echo "==> Done! Run '~/.cargo/bin/kanade doctor' to verify your environment."
