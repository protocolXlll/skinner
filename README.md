# Skinner

Skins for the Steam Deck interface. Skinner runs in the background, installs
skins and keeps itself and the skins up to date. Turn skins on and off in the
quick access menu, on the Skinner tab.

## Install

1. Switch the Deck to Desktop Mode.
2. Download [Install-Skinner.desktop](https://github.com/protocolXlll/skinner/releases/latest/download/Install-Skinner.desktop).
3. Double-click it. A terminal opens; wait for "Skinner is installed".
4. Go back to Game Mode. The skin appears in a few seconds.

## Updates

Once an hour Skinner checks for new versions of itself and of the skins and
installs them.

## Steam class names

Steam's UI names its classes with hashes. Skins write readable names
(`quickaccessmenu_Tab`), and Skinner swaps in Steam's hashes from
`classes.json`, which it downloads from this repository once an hour.
`tools/build_class_table.py` rebuilds that table when Steam reworks its UI.

## Uninstall

In Desktop Mode, open Konsole and run:

```sh
curl -fsSL https://github.com/protocolXlll/skinner/releases/latest/download/uninstall.sh | bash
```

## License

[MIT](LICENSE).

Not affiliated with Valve. Steam and Steam Deck are trademarks of Valve Corporation.
