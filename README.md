# Versions Panel for SolidCraft

A native, docked **Versions** panel plugin for [SolidCraft](https://github.com/tangency-labs/solidcraft) that lets you save, label, annotate, and reopen standalone `.sc` design snapshots without ever risking or dirtying your active design.

## Features

- **Native docked panel** (`Versions`) — docks on the left, right, or bottom using SolidCraft's own theme and controls.
- **Save… & 1-click Quick Save** — save a snapshot with an optional custom name and note, or hit **Quick** to instantly save `<DesignName> v1`, `v2`, `v3`, …
- **Read-only Open** — click **Open** (or double-click any row) to open a snapshot read-only in a new tab so historical versions can't be accidentally overwritten and your current tab stays untouched.
- **Edit & non-destructive Remove** — rename or update notes on saved versions anytime; **Remove** hides entries from the panel while keeping every `.sc` snapshot safely on disk.
- **Local timestamps (`TZ`)** — set your UTC offset once (e.g. `1` for UTC+1, `-5` for UTC-5) stored in per-user settings.
- **Bulletproof storage** — timestamped `.sc` snapshot filenames (never overwrites existing snapshots), per-folder product isolation, automatic `.bak` index recovery, and zero vendor lock-in (every snapshot is a standard `.sc` file).

## Installation

1. Download **`versions-panel.zip`** from the [latest release](https://github.com/Rechooo/versions-history/releases/latest).
2. In SolidCraft, open **Preferences › Plugins → Install plugin…** and select `versions-panel.zip`.
3. Choose a folder for the **`versions`** grant (where your snapshots will be stored) and click **Install**.
4. Open the panel from the **Plugins** ribbon tab (`open-panel`), and click **TZ** once to set your local timezone offset.

## Building from Source

Requires Rust (`wasm32-unknown-unknown` target), `wasm-tools`, and `solidcraft-cli`:

```bash
cd versions-panel-src
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/versions_panel_src.wasm -o ../versions-panel/versions-panel.wasm
cd ..
solidcraft-cli plugin check versions-panel
solidcraft-cli plugin test versions-panel --require-cases
```

## License

MIT — see [LICENSE](LICENSE).
