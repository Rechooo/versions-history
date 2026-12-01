# Version History for SolidCraft

A native, docked **Versions** panel plugin for [SolidCraft](https://github.com/tangency-labs/solidcraft) that lets you save, label, annotate, and reopen standalone `.sc` design snapshots without ever risking or dirtying your active design.

## Features

- **Native docked panel** (`Version History · Versions`) — docks cleanly on the left, right, or bottom using SolidCraft's own theme and controls.
- **Save… & 1-click Quick Save** — save a snapshot with an optional custom name and note, or hit **Quick Save** to instantly snapshot `<DesignName> v1`, `v2`, `v3`, …
- **Compact Note preview + Full Note viewer** — keeps the versions table compact (notes truncate cleanly after 10 characters with `…`); click any version row to read its complete note right below the table.
- **Read-only Open** — click **Open** (or double-click any row) to open a snapshot read-only in a new tab so historical versions can't be accidentally overwritten and your current tab stays untouched.
- **Edit & non-destructive Remove** — rename or update notes on any version anytime; **Remove** soft-hides entries from the panel while keeping every `.sc` file and metadata record safely on disk.
- **Bulletproof storage**:
  - Timestamped snapshot filenames (`<product>__v001__YYYYMMDD-HHMMSS.sc`) with overwrite protection so an older snapshot can never be clobbered.
  - Per-folder product isolation so designs with the same filename in different project folders never collide.
  - Automatic `.bak` backup and corruption recovery for the version index.
  - Zero vendor lock-in: every snapshot is a normal standalone `.sc` file you can open directly with **File › Open**.
- **Optional timezone offset** — SolidCraft's WASM sandbox only exposes UTC time, so an optional `set-timezone` command is available in the **Plugins** menu if you want local clock display (e.g. `1` for UTC+1, `-5` for UTC-5).

## Installation

1. Download **`versions-panel.zip`** from the [latest release](https://github.com/Rechooo/versions-history/releases/latest).
2. In SolidCraft, open **Preferences › Plugins → Install plugin…** and select `versions-panel.zip`.
3. Pick a folder for the **`versions`** grant (where snapshots will be saved) and click **Install**.
4. Open the panel from the **Plugins** ribbon tab (`open-panel`).

## Panel Controls

| Button | Action |
| --- | --- |
| **Save…** | Save a snapshot with an optional custom name and note |
| **Quick Save** | Instantly save `<DesignName> vN` with one click |
| **Open** | Open the selected version read-only in a new tab (or double-click a row) |
| **Edit** | Rename or edit the note on the selected version |
| **Remove** | Hide the selected version from the panel (keeps the `.sc` file on disk) |
| **Refresh** | Reload the version list for the active design |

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
