# Severo

Named after Severo Ochoa, the Spanish biochemist who received the 1959 Nobel Prize in Physiology or Medicine for work on RNA synthesis.

A local-first lab notebook and bench tools for molecular and cell biology. It runs on your computer, keeps everything in one JSON file and sends nothing anywhere. The interface is in English.

> Beta software. Keep backups, and check calculator results before you weigh or pipette.

## Features

**Records**
- **Overview:** what needs attention today: passages, low and expiring reagents, running timers.
- **Notebook:** dated entries with tags, status and links to protocols and plates.
- **Protocols:** step lists with timed runs.
- **Plates:** 6, 12, 24, 48 and 96-well maps with samples, conditions, replicates, a colour legend and TSV/CSV copy.

**Cells and materials**
- **Cell culture:** lines, passages, mycoplasma tests, and a log of frozen and thawed vials.
- **Strains & stocks:** plasmids, bacteria, yeast, cell lines and viruses with their freezer position.
- **Inventory:** reagents with lot, quantity, refill level and expiry date.

**Bench**
- **Timers:** several at once; they keep counting while the app is closed.
- **Calculators:**
  - Solutions: molarity, dilution, serial dilution
  - Nucleic acids: quantification, primer tools (Tm, GC content, reverse complement), PCR mix, ligation
  - Cells: seeding
  - Equipment: centrifuge (RCF and RPM)

## Install

Download the file for your system from [Releases](https://github.com/ykantguillecode/Severo/releases). Linux packages are x86_64.

| System | File | How to install |
|---|---|---|
| Debian, Ubuntu | `.deb` | `sudo apt install ./severo_*.deb` |
| Fedora, openSUSE | `.rpm` | `sudo dnf install ./severo-*.rpm` or `sudo zypper install ./severo-*.rpm` |
| Other Linux | `.AppImage` | `chmod +x Severo-*.AppImage`, then run it |
| macOS 11 or later | `.dmg` | Open it and drag Severo to Applications |

The macOS app is not notarized. The first time, right-click it and choose **Open** (on macOS 15 or later: System Settings > Privacy & Security > Open Anyway).

To check a download, put `SHA256SUMS` next to it and run `sha256sum -c --ignore-missing SHA256SUMS`.

## Your data

| System | File |
|---|---|
| Linux | `~/.local/share/severo/lab.json` (or under `$XDG_DATA_HOME`) |
| macOS | `~/Library/Application Support/severo/lab.json` |

- Severo was formerly called LabTools. On first run, if Severo has no data yet, your LabTools file and its backups are copied automatically; the originals are left in place. Changes made in LabTools afterwards are not carried over.
- Set `SEVERO_DATA` to use a different file (the old `LABTOOLS_DATA` still works).
- Backups go to a `backups` folder next to the file. You can export and restore them from Settings.
- A second window on the same file opens read-only.
- Files saved by this version must not be opened with 0.1.0-alpha: it would drop plates and the freezer log when saving.

## Build from source

You need a recent stable [Rust](https://rustup.rs) toolchain. On Linux you also need the development libraries listed in [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

```sh
cargo run --release
cargo run -- --demo     # example lab; your data is not touched
```

Before sending a change:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The code is organised by feature: each folder in `src/` holds that feature's data, rules and screen. Packaging scripts are in `packaging/`; pushing a `v<version>` tag builds and publishes a release.

## License

[GPL-3.0](LICENSE). The bundled Inter font has its own licence in [`assets/fonts/LICENSE.txt`](assets/fonts/LICENSE.txt).
