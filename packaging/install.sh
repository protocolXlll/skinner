#!/usr/bin/env bash
set -euo pipefail

REPO="protocolXlll/skinner"
DOWNLOADS="https://github.com/$REPO/releases/latest/download"
HOME_DIR="$HOME/.local/share/skinner"
UNIT_DIR="$HOME/.config/systemd/user"
STEAM_DIR="$HOME/.steam/steam"

echo "Installing Skinner..."
if [ ! -d "$STEAM_DIR" ]; then
  echo "Steam was not found at $STEAM_DIR" >&2
  exit 1
fi
mkdir -p "$HOME_DIR/bin" "$UNIT_DIR"

curl -fL --progress-bar -o "$HOME_DIR/bin/skinner.new" "$DOWNLOADS/skinner-x86_64-linux"
chmod 755 "$HOME_DIR/bin/skinner.new"
mv "$HOME_DIR/bin/skinner.new" "$HOME_DIR/bin/skinner"
curl -fsSL -o "$UNIT_DIR/skinner.service" "$DOWNLOADS/skinner.service"

touch "$STEAM_DIR/.cef-enable-remote-debugging"

systemctl --user daemon-reload
systemctl --user enable skinner.service
systemctl --user restart skinner.service

echo
echo "Skinner is installed. Switch to Game Mode: skins appear in a few seconds."
echo "Turn skins on and off in the quick access menu, on the Skinner tab."
