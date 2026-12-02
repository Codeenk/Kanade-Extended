#!/usr/bin/env bash
set -euo pipefail

echo "==> Stopping and disabling kanade.service..."
systemctl --user disable --now kanade.service 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/kanade.service"
systemctl --user daemon-reload || true

echo "==> Removing kanade binary..."
rm -f "$HOME/.cargo/bin/kanade"

echo "==> Kanade-Extended uninstalled. Personal configs (~/.config/kanade, ~/.config/niri) were preserved."
