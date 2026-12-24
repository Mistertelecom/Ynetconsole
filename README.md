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
    <img alt="Version 0.5.3" src="https://img.shields.io/badge/version-0.5.3-93b4f5?style=flat-square" />
    <img alt="Rust 10 crates" src="https://img.shields.io/badge/Rust-10_crates-b7410e?style=flat-square" />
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

> [!NOTE]
> Ynetconsole runs on **Windows and Linux**; macOS is not supported for now.
> The interface is available in **English and Brazilian Portuguese**: it follows the system language and
> can be changed in **Settings**. Connections were tested against lab servers (the project's
> own and [AsyncSSH](https://github.com/ronf/asyncssh)) and, over SSH, Cisco and Huawei equipment in production.
> Other vendors, and Telnet on physical equipment, still need testing.

## Visual Tour

<div align="center">
  <img src="docs/img/terminal.png" alt="Two SSH sessions side by side" width="100%" />
  <br />
  <sub>Two sessions side by side, with the connection state of each one. All data shown is fictitious.</sub>
  <br /><br />
  <img src="docs/img/devices.png" alt="Device tree with groups and the device table" width="100%" />
  <br />
  <sub>Groups and subgroups on the left, the device table on the right.</sub>
  <br /><br />
  <img src="docs/img/device.png" alt="Details of one device" width="100%" />
  <br />
  <sub>Device details, with the equivalent command ready to copy (never the password).</sub>
</div>

## Highlights

**Connections**

- **SSH** with password, `keyboard-interactive` or private key (OpenSSH, PEM, PPK, with passphrase).
- **Host keys are always checked:** you confirm the fingerprint the first time, and a changed key blocks
  the connection until you remove the old one in **Settings**.
- **Old equipment:** SHA-1 key exchange, CBC ciphers and `ssh-rsa` are off by default and enabled per device.
- **Telnet** with option negotiation (terminal type, window size, echo), Latin-1 or UTF-8, and automatic
  login when the device has a saved password.
- **SSH jump:** reach a device through another one (up to 4 in a row), including Telnet behind an SSH jump.
  The key of every server on the way is checked.
- **Command book:** the book at the top left, on every screen, opens a panel on the right with the usual
  commands of the active or selected device's system, connected or not (optical signal, interfaces,
  routes, health). Click to copy, or type it in the terminal without sending. Covers Cisco IOS-XE and
  NX-OS, RouterOS, Huawei VRP, Parks, Digistar, FiberHome, Datacom, Proxmox, Linux and airOS.
- **Tabs** (up to 100 sessions), duplicate, reconnect with backoff after a drop. A rejected password is
  never retried automatically, so routers and OLTs do not lock you out.

**Terminal**

- **Split panes:** drag a device or a tab to one side of an open terminal to watch several at once.
  Resize by the line between them; double-click it to make them equal.
- xterm.js with colors and Unicode, search, clickable links (`Ctrl`+click), resize forwarded to the device.
- **Highlighting** of IPs, MACs, interfaces, link states and measures in output that arrives without
  color. Only the display changes: copy, search and the device's own colors are untouched.
- Session header with protocol, user and address, connected time and quick actions.
- Multi-line paste asks first and shows the lines that will be sent.
- Output is flow-controlled: the app stops reading the socket while the screen catches up, so a long
  `show` does not grow memory without limit or drop text.

**Inventory**

- Devices, groups and subgroups with drag and drop, favorites, vendor and tag views, search.
- Vendor symbols and colors, a filter by vendor, and a dot on devices with an open session.
- Saved credentials shared by many devices. A credential in use cannot be deleted.
- JSON and CSV export and import (**passwords are never exported**), database backup and restore.
- Connection history.
- **Secrets stay in the OS vault** (Windows Credential Manager, or the Secret Service on Linux). The database only records that a secret
  exists, and the frontend never receives it back.

| Shortcut | Action |
|---|---|
| `Ctrl+N` | New device |
| `Ctrl+K` / `Ctrl+F` | Search the inventory (outside the terminal) |
| `Enter` | Connect to the selected device, or open a group |
| `F2` | Edit the device or rename the group |
| `Delete` | Delete (asks first) |
| Right click | Actions menu |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next or previous session |
| `Ctrl+Shift+D` / `Ctrl+Shift+W` | Duplicate or close the session |
| `Ctrl+Shift+F` | Search the terminal |
| `Ctrl+C` / `Ctrl+Shift+C` | Copy the selection (`Ctrl+C` without a selection goes to the device) |
| `Ctrl+V` / `Shift+Insert` | Paste |

## Architecture

```
Svelte UI ── invoke / channel ──► src-tauri ──► session ──► transport ──► ssh | telnet
                                      └───────► manager ──┬──► db (SQLite)
                                                          └──► vault (OS secret store)
```

| Path | Role |
|---|---|
| `crates/core` | Types, validation and errors, without I/O |
| `crates/db` | SQLite, versioned migrations, backup and restore |
| `crates/vault` | OS secret store |
| `crates/manager` | Use cases, keeping database and vault consistent; import and export |
| `crates/transport` | The contract both protocols implement |
| `crates/ssh` · `crates/telnet` | SSH (on `russh`) and Telnet |
| `crates/session` | One task per session: state, batching, backpressure, reconnection |
| `crates/testserver` | Lab SSH server used by the tests |
| `src-tauri` | App shell: state, logging, commands and per-command permissions |
| `src` | Svelte interface |

Decisions, data model, session design and risks: [docs/ARQUITETURA.md](docs/ARQUITETURA.md) (Portuguese).

## Installation & Quick Start

Download from [Releases](https://github.com/Mistertelecom/Ynetconsole/releases) and compare the file
with the `.sha256` published next to it. Nothing is code-signed.

| System | File | Notes |
|---|---|---|
| Windows 10/11 | `*-setup.exe` | SmartScreen warns before running it |
| Debian, Ubuntu 22.04+ | `*.deb` | `sudo apt install ./Ynetconsole_*.deb` |
| Other distributions | `*.AppImage` | `chmod +x`, then run it |

On Linux, saved passwords need a Secret Service provider (GNOME Keyring or KWallet). Without one the app
says so instead of storing passwords in plain text.

The Windows build is tested by hand. The Linux packages are built by CI, which installs the `.deb` and
checks that the app starts; **they have not been used by hand yet.**

To build from source you need stable Rust, Node 22 or newer and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system (on Windows, WebView2 and
the Microsoft C++ build tools; on Linux, WebKitGTK 4.1).

```sh
git clone https://github.com/Mistertelecom/Ynetconsole.git
cd Ynetconsole
npm install
npx tauri dev                  # development, with hot reload
npx tauri build                # Windows: NSIS installer under target/release/bundle
npx tauri build --bundles deb,appimage    # Linux packages
```

### Tests

```sh
npm run build                                    # the Tauri crate embeds dist/
cargo test --workspace                           # includes real SSH and Telnet sessions on 127.0.0.1
cargo test -p ynetconsole-vault -- --ignored     # writes and deletes one item in the real OS vault
cargo clippy --workspace --all-targets -- -D warnings
npm run check                                    # svelte-check
npm test                                         # tree and search
```

A lab SSH server for manual tests: `cargo run -p ynetconsole-testserver -- --ssh-port 2222`.

## Data and Configuration

Everything lives in `%APPDATA%\br.ynetconsole.desktop` on Windows and
`~/.local/share/br.ynetconsole.desktop` on Linux: the `ynetconsole.db` database and the `logs` folder
(7 days). The **Settings** screen shows the paths in use.

To use another folder (testing, separate profile), set `YNETCONSOLE_DATA_DIR` before launching. The
folder changes, but the vault is still the one of the OS user.

**Settings** also exports and imports the inventory (JSON or CSV) and backs up or restores the database.
A restore is applied on the next start (and can be canceled until then), and the previous database is kept beside it. Passwords do not
travel with any of these files, because they live in the vault.

## Memory Footprint

Measured on Windows 11 with the 0.1.0 release build, idle, no devices (the app plus the WebView2
processes): 98 MB of private working set summed, 186 MB of private commit, of which `ynetconsole.exe`
alone holds 8 MB. It was not measured again with open sessions.

The automated tests open 50 simultaneous SSH sessions and check that closing them leaves no connection
behind, and that a session stops reading at about 512 KiB of unconfirmed output.

## Security

Secrets go to the OS vault, never to SQLite, to exports or to logs. Telnet sends everything, including the
password, in clear text. The database is **not** encrypted: hosts, user
names and descriptions are readable by anyone with access to your user profile. See
[SECURITY.md](SECURITY.md) for the threat model and how to report a vulnerability.

## Roadmap

Planning, foundation, inventory, SSH and Telnet, terminal and packaging are done. Still open:

- Validate with more vendors, especially OLTs.
- Long-running tests (hours) and memory measurement with many open sessions.
- Code signing.
- Testing the Linux packages by hand on real distributions.
- Saving session output to a file, and command history.

## Documentation

[Architecture](docs/ARQUITETURA.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) ·
[Dependency licenses](DEPENDENCY_LICENSES.md)

## License

[GPL-3.0-only](LICENSE).
