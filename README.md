<div align="center">
  <img alt="Ynetconsole logo" src="src-tauri/icons/app-icon.svg" width="88" />

  <h1>Ynetconsole</h1>
  <p>
    <strong>Desktop manager for SSH and Telnet access to network equipment — Rust, Tauri 2 and Svelte.</strong><br />
    Built for network technicians, system administrators and ISP infrastructure teams.
  </p>

  <p>
    <a href="https://github.com/Mistertelecom/Ynetconsole/actions/workflows/ynetconsole.yml">
      <img alt="CI Status" src="https://github.com/Mistertelecom/Ynetconsole/actions/workflows/ynetconsole.yml/badge.svg" />
    </a>
    <img alt="Version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-93b4f5?style=flat-square" />
    <img alt="Rust 5 crates" src="https://img.shields.io/badge/Rust-5_crates-b7410e?style=flat-square" />
    <img alt="Tauri 2 Desktop" src="https://img.shields.io/badge/Desktop-Tauri_2-24c8db?style=flat-square" />
    <a href="LICENSE">
      <img alt="License GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" />
    </a>
  </p>

  <p>
    <a href="#highlights">Highlights</a> ·
    <a href="#visual-tour">Screenshots</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#installation--quick-start">Quick Start</a> ·
    <a href="#security">Security</a> ·
    <a href="#roadmap">Roadmap</a>
  </p>
</div>

> [!IMPORTANT]
> **Ynetconsole does not open connections yet.** Version 0.1.0 registers and organizes your equipment.
> SSH, Telnet and the terminal are the next phases — see the [roadmap](#roadmap).
> The interface is in Brazilian Portuguese.

## Visual Tour

<div align="center">
  <img src="docs/img/devices.png" alt="Device tree with groups and the device table" width="100%" />
  <br />
  <sub>Groups and subgroups on the left, the device table on the right. All data shown is fictitious.</sub>
  <br /><br />
  <img src="docs/img/device.png" alt="Details of one device" width="100%" />
  <br />
  <sub>Device details, with the equivalent command ready to copy (never the password).</sub>
</div>

## Highlights

- **Devices:** create, edit, duplicate, delete and favorite.
- **Organization:** groups and subgroups with drag and drop; the list can also be grouped by vendor or tag.
- **Search:** name, address, port, protocol, user, vendor, model, description, tag and group.
- **Saved credentials:** one access shared by many devices. A credential in use cannot be deleted.
- **Secrets stay in the OS vault** (Windows Credential Manager). The database only records that a secret
  exists, and the frontend never receives it back.
- **Telnet is flagged as unencrypted** in the form, the details view and the status bar.
- **Safe deletes:** removing a group keeps its equipment, which moves one level up.

| Shortcut | Action |
|---|---|
| `Ctrl+N` | New device |
| `Ctrl+K` / `Ctrl+F` | Search |
| Arrows, `Home`, `End` | Move through the tree |
| `Enter` | Open the item |
| `F2` | Edit the device or rename the group |
| `Delete` | Delete (asks first) |
| Right click | Actions menu |

## Architecture

```
Svelte UI ── invoke ──► src-tauri (commands) ──► manager ──┬──► db (SQLite)
                                                           └──► vault (OS secret store)
                              core: types, validation, errors (no I/O)
```

| Path | Role |
|---|---|
| `crates/core` | Types, validation and errors, without I/O |
| `crates/db` | SQLite and versioned migrations |
| `crates/vault` | OS secret store |
| `crates/manager` | Use cases, keeping database and vault consistent |
| `src-tauri` | App shell: state, logging, commands and per-command permissions |
| `src` | Svelte interface |

Decisions, data model, session design and risks: [docs/ARQUITETURA.md](docs/ARQUITETURA.md) (Portuguese).

## Installation & Quick Start

There are no pre-built binaries yet. Build from source.

Requirements: stable Rust, Node 22 or newer and, on Windows, WebView2 (included in Windows 11) and the
Microsoft C++ build tools. The [Tauri prerequisites](https://tauri.app/start/prerequisites/) cover every
platform. **Only Windows has been run and tested.**

```sh
git clone https://github.com/Mistertelecom/Ynetconsole.git
cd Ynetconsole
npm install
npx tauri dev                  # development, with hot reload
npx tauri build --no-bundle    # binary at target/release/ynetconsole
```

### Tests

```sh
npm run build                                    # the Tauri crate embeds dist/
cargo test --workspace                           # core, database, in-memory vault and use cases
cargo test -p ynetconsole-vault -- --ignored     # writes and deletes one item in the real OS vault
cargo clippy --workspace --all-targets -- -D warnings
npm run check                                    # svelte-check
npm test                                         # tree and search
```

## Data and Configuration

On Windows everything lives in `%APPDATA%\br.ynetconsole.desktop`: the `ynetconsole.db` database and the
`logs` folder (7 days). The **Ajustes** screen shows the paths in use.

To use another folder (testing, separate profile), set `YNETCONSOLE_DATA_DIR` before launching. The
folder changes, but the vault is still the one of the OS user.

There is no backup, restore, import or export yet. To copy the database, close the app first. Passwords
do not travel with it, because they live in the vault.

## Memory Footprint

Measured on Windows 11, release build, no devices registered, idle for 20 s (7 processes: the app and
the WebView2 ones):

| Measure | Value |
|---|---|
| Private working set, summed | 98 MB |
| Private commit, summed | 186 MB |
| `ynetconsole.exe` alone, private working set | 8 MB |

Adding plain working sets gives 370 MB, but that counts shared memory several times. Usage with open
sessions can only be measured once sessions exist.

## Security

Secrets go to the OS vault, never to SQLite or to a file. The database is **not** encrypted: hosts, user
names and descriptions are readable by anyone with access to your user profile. See
[SECURITY.md](SECURITY.md) for the threat model and how to report a vulnerability.

## Roadmap

| Phase | Status |
|---|---|
| 1 Planning | done |
| 2 Foundation | done |
| 3 Device management | done |
| 4 Connectivity (SSH and Telnet) | planned |
| 5 Terminal | planned |
| 6 Security | vault and minimal permissions only |
| 7 Load tests and optimization | planned |
| 8 Installer and distribution | planned |

The connection history and command history tables already exist, but nothing uses them yet.

## Documentation

[Architecture](docs/ARQUITETURA.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) ·
[Dependency licenses](DEPENDENCY_LICENSES.md)

## License

[GPL-3.0-only](LICENSE).
