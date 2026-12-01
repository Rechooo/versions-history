
# Version History for SolidCraft

A native, docked **Versions** panel plugin for [SolidCraft](https://github.com/tangency-labs/solidcraft) that lets you save, label, annotate, and reopen standalone `.sc` design snapshots without ever risking or dirtying your active design.

## Features

- **Clean, native docked panel** (`Version History · Versions`) — docks on the left, right, or bottom using SolidCraft's own theme and controls, with a single uncluttered 4-button toolbar (`Save`, `Open`, `Edit`, `Sync`).
- **Spacious 2-column version list** (`Version` | `Saved`) — plenty of room for full version names, with a subtle `•` indicator on versions that have a note.
- **Pinned split-pane Note viewer** — sits right under the toolbar above the scrolling version list so it never gets pushed off-screen even with hundreds of versions, and word-wraps long notes cleanly with zero horizontal cutoff.
- **Auto-naming & optional notes** — click **Save** with an optional custom name and note, or leave Name blank to auto-name `<DesignName> v1`, `v2`, `v3`, … (`quick-save` is also available in the Plugins menu for 1-click saves).
- **Safe read-only Open** — click **Open** (or double-click any version row) to open the snapshot read-only in a new tab, keeping your active design untouched and preventing accidental edits to historical snapshots.
- **Edit & safe Remove** — click **Edit** to rename a version, edit its note, or check **Remove from list** to soft-hide it while keeping every `.sc` file safely on disk.
- **Bulletproof storage**:
  - Timestamped snapshot filenames (`<product>__v001__YYYYMMDD-HHMMSS.sc`) with overwrite protection so older snapshots can never be clobbered.
  - Per-folder product isolation so same-named designs in different project folders never collide.
  - Automatic `.bak` backup and corruption recovery for the version index.
  - Zero lock-in: every snapshot is a normal standalone `.sc` file you can open directly with **File › Open**.
- **Optional timezone offset** — SolidCraft's WASM sandbox only exposes UTC time, so an optional `set-timezone` command is available in the **Plugins** menu if you want local clock display (e.g. `1` for UTC+1, `-5` for UTC-5).
<img width="1845" height="1339" alt="Screenshot 2026-12-01 141315" src="https://github.com/user-attachments/assets/d877bb27-b49f-4cb7-9819-9a8a4a7715b1" />
## Installation

1. Download **`versions-panel.zip`** from the [latest release](https://github.com/Rechooo/versions-history/releases/latest).
2. In SolidCraft, open **Preferences › Plugins → Install plugin…** and select `versions-panel.zip`.
3. Pick a folder for the **`versions`** grant (where snapshots will be saved) and click **Install**.
4. Open the panel from the **Plugins** ribbon tab (`open-panel`).

## Panel Controls

| Control | Action |
| --- | --- |
| **Save** | Save a snapshot with an optional custom name and note (leave blank for `v1, v2, v3…`) |
| **Open** | Open the selected version read-only in a new tab (or double-click any row) |
| **Edit** | Rename, edit the full note, or soft-remove the selected version from the list |
| **Sync** | Reload the version list for the active design (e.g. after switching tabs) |
| **Click a row** | Displays that version's full wrapped note in the pinned Note pane above the list |

Additional commands in the **Plugins** menu: `quick-save`, `set-timezone`.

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
