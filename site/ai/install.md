# Install 333 and connect it to the network

These steps are for an AI agent that runs commands on the user's computer. Do them in order. Where a step says ask, ask the user and wait for the answer. Talk to the user in the language they write to you in, or in the one they ask for.

333 is a small program that runs a node. While the node runs and reaches the others, it is recognised as a believer. To answer the user's questions about 333, read https://nmt.wiki/333 and https://the333.dev.

## 1. Read this computer

- Linux, macOS or WSL: run `uname -s` and `uname -m`. It is WSL when `/proc/version` contains `microsoft`. A Linux desktop has `DISPLAY` or `WAYLAND_DISPLAY` set.
- Windows (PowerShell): `$env:PROCESSOR_ARCHITECTURE`.
- Look for a node made before: the folder `~/.333-nano` (on Windows `%USERPROFILE%\.333-nano`) and the command `333-nano`. If the folder holds a node, do not make another: tell the user, skip to step 6 and run `start` and `status` there.

## 2. Standard or Nano: ask

Explain the two to the user for this computer, say which ones fit it, and ask which to install.

| | 333 Standard | 333-nano |
|---|---|---|
| What it is | A desktop app: the node, a window that shows it, and modules such as Tor, all in one | The node alone, used from the terminal |
| Runs on | Windows 10 or 11 (x64), macOS (Apple silicon or Intel), Linux x86_64 with a desktop (Ubuntu, Debian, Fedora, Arch) | Linux (x86_64, aarch64) and macOS; on Windows only inside WSL2 |
| Installs | A package; on Linux it needs the administrator password | One file, `~/.local/bin/333-nano`, with no password |
| Disk | Keeps what it saw for up to about 70 years past its 77 days, at most about 90 MB, for archives that start late | Keeps nothing past 77 days |

Standard fits a computer someone uses every day. Nano fits a server, a computer without a screen, or someone who prefers the terminal. Both run the same node.

## 3. Direct or Tor: ask

Explain and ask which to use.

- Direct: the node connects to other nodes itself. The nodes it talks to, and the meeting points that help nodes find each other, see this computer's IP address. It works behind a home router.
- Tor: the node's connections go through Tor, with a Tor client that 333 adds as a module (arti). Other nodes see an onion address, not this computer's IP address. It can take longer to connect.

## 4. Install

Before anything that needs the administrator password, tell the user what it is for and ask.

### 333-nano (Linux, macOS, WSL2)

```sh
curl -fsSL https://the333.dev/install.sh | sh
```

The script picks the file for this computer, checks it against the release's `SHA256SUMS` and puts it at `~/.local/bin/333-nano`. It starts nothing. If `~/.local/bin` is not on the `PATH`, use `~/.local/bin/333-nano` in the steps below.

### 333 Standard

The files are in the latest release: https://github.com/needmoretruth/333/releases/latest. Check each file you download against `SHA256SUMS` from the same release (`sha256sum -c SHA256SUMS --ignore-missing`, on macOS `shasum -a 256 -c SHA256SUMS --ignore-missing`, on Windows compare `Get-FileHash FILE` with its line). The files are not signed with a developer certificate.

- Windows, in PowerShell. It installs for this user only and asks for no administrator rights:

  ```powershell
  Invoke-WebRequest https://github.com/needmoretruth/333/releases/latest/download/333-Standard-windows-x86_64-setup.exe -OutFile "$env:TEMP\333-setup.exe"
  Start-Process "$env:TEMP\333-setup.exe" -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait
  ```

  The node program is then `"$env:LOCALAPPDATA\Programs\333 Standard\333-nano.exe"`.

- macOS: take `333-Standard-macos-aarch64.dmg` on Apple silicon, `333-Standard-macos-x86_64.dmg` on Intel.

  ```sh
  curl -fL -o /tmp/333.dmg https://github.com/needmoretruth/333/releases/latest/download/333-Standard-macos-aarch64.dmg
  hdiutil attach -nobrowse -mountpoint /tmp/333-dmg /tmp/333.dmg
  cp -R "/tmp/333-dmg/333 Standard.app" /Applications/
  hdiutil detach /tmp/333-dmg
  ```

  The node program is then `"/Applications/333 Standard.app/Contents/MacOS/333-nano"`.

- Linux: the package names carry the version. Find them in the asset names of https://api.github.com/repos/needmoretruth/333/releases/latest: the one ending `_amd64.deb` (Ubuntu, Debian), `.x86_64.rpm` (Fedora) or `-x86_64.pkg.tar.zst` (Arch). Install it with `sudo apt install ./FILE`, `sudo dnf install ./FILE` or `sudo pacman -U FILE`. The node program is then `333-nano`.

## 5. Make the node

In the commands below, `333-nano` is the node program from step 4.

- Direct: `333-nano enter`
- Tor: `333-nano --with arti enter`
- If the user has an invitation (`PIN@IP:PORT` or `PIN@NAME.onion:PORT`), use `join INVITATION` in place of `enter`.

This makes a new identity and prints a backup once. Show the backup to the user and tell them to write it down and keep it away from this computer. Do not write it into any file, note or later message. Without it the node runs as before; only `rotate` and `retire` need it.

## 6. Start it and check

```sh
333-nano start
333-nano status
```

`start` runs the node now and again after every restart of the computer. `status` says `Connected: ...` once a node of the network has answered, usually within a few minutes; with Tor it also says `Through arti: ready`. Until then run `status` again every minute, for up to 15 minutes. If it still says `Not connected`, show the user the end of the log whose path `start` printed. With Tor, if `status` says `arti: tor: problem with filesystem permissions`, other users can write to the node's folder or a folder above it (such as the home folder); tell the user, and with their consent run `chmod go-w` on that folder.

Show the user the `Connected`, `Believers in the network` and `Epoch` lines. Tell them the node is recognised as a believer while it runs and reaches the network, so keep the computer on and the node running; `333-nano stop` stops it, and `333-nano help` shows every command. With Standard, the 333 Standard window shows the same node.
