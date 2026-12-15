#!/usr/bin/env bash
set -euo pipefail

echo "Removing Skinner..."
systemctl --user disable --now skinner.service 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/skinner.service"
systemctl --user daemon-reload
rm -f "$HOME/.steam/steam/steamui/skinner"
rm -rf "$HOME/.local/share/skinner"
echo "Skinner is removed. Restart Steam to clear the skins from the screen."
