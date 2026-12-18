# ThinkPad Fan

[![Build](https://github.com/XniceCraft/thinkpad-fan/actions/workflows/build.yml/badge.svg)](https://github.com/XniceCraft/thinkpad-fan/actions/workflows/build.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-lightgrey)

A small desktop app to control Thinkpads Fan.

**Features**

- Live CPU and sensor temperatures, current fan speed, and cpu max temperature.
- Four operating modes, switchable from the window or the tray menu.
- A configurable seven-step Smart curve with 3 °C hysteresis.

**Modes**

| Mode   | Behaviour                                                                 |
| ------ | ------------------------------------------------------------------------- |
| BIOS   | Firmware controls the fan; the app only reads sensors.                    |
| Smart  | Fan level follows the Smart curve, rising and falling with temperature.    |
| Max    | Fan runs at full speed.                                                   |
| Manual | Fan level is fixed at a value from 0 to 7.                                |

**Configuration**

Settings live in `thinkpad-fan.ini` next to the executable and are written as you
change the theme or layout.

| Key                    | Values                 | Meaning                                        |
| ---------------------- | ---------------------- | ---------------------------------------------- |
| `theme`                | `dark`, `light`        | UI theme.                                      |
| `ui`                   | `default`, `compact`   | Window layout.                                 |
| `level-1` … `level-7`  | integers, increasing   | Smart curve thresholds in °C.                  |
| `level-max`            | integer or `off`       | Temperature that triggers full speed.          |

Defaults are `45, 50, 55, 60, 68, 75, 83` with `level-max=90`. If the file contains
invalid values, the app offers to reset it to defaults instead of starting with a
broken configuration.

Keep the executable in a directory you can write to, otherwise settings cannot be
saved. The app is not affiliated with Lenovo and only supports ThinkPad hardware.

## Installation

Prebuilt archives are published on the
[Releases](https://github.com/XniceCraft/thinkpad-fan/releases/latest) page. The
Linux archive also contains the privileged helper and its systemd unit.

### Windows

1. Download `thinkpad-fan-windows-x86-64.zip` from Releases and extract it to a
   writable folder.
2. Install the [PawnIO](https://pawnio.eu/) driver. The app loads its bundled
   `LpcThinkpadEC` and `LpcACPIEC` PawnIO modules to reach the embedded controller.
3. Run `thinkpad-fan.exe` and accept the UAC prompt. Hardware access requires
   elevation, so the app relaunches itself as administrator.
4. The app starts in the notification area. Use the tray menu to open the window,
   switch modes, or exit.

### Linux

1. Download `thinkpad-fan-linux-x86-64.zip` from Releases and extract it.
2. Make sure `thinkpad_acpi` exposes fan control:

   ```sh
   ls /sys/class/hwmon/*/pwm1_enable
   ```

3. Install and enable the helper from the extracted files:

   ```sh
   sudo install -Dm755 thinkpad-fan-service /usr/lib/thinkpad-fan/thinkpad-fan-service
   sudo install -Dm644 thinkpad-fan.conf /etc/sysusers.d/thinkpad-fan.conf
   sudo install -Dm644 thinkpad-fan.service /etc/systemd/system/thinkpad-fan.service
   sudo install -Dm644 thinkpad-fan.desktop /usr/share/applications/thinkpad-fan.desktop
   sudo install -Dm644 thinkpad-fan.svg /usr/share/icons/hicolor/scalable/apps/thinkpad-fan.svg
   sudo systemd-sysusers
   sudo systemctl daemon-reload
   sudo systemctl enable --now thinkpad-fan
   sudo update-desktop-database /usr/share/applications
   sudo gtk-update-icon-cache /usr/share/icons/hicolor
   ```

4. Allow your user to use the socket, then log back in:

   ```sh
   sudo usermod -aG thinkpad-fan "$USER"
   ```

5. Run the app without `sudo`:

   ```sh
   ./thinkpad-fan
   ```

6. If write still failed, restart your system and try again.

More detail about the service, socket permissions, and fallback behaviour is in
[packaging/README.md](packaging/README.md).

### Build from source

Requires a stable Rust toolchain.

- **Windows**: build with `cargo build --release` and run
  `target\release\thinkpad-fan.exe`.
- **Linux**: install the build dependencies, build with
  `cargo build --release`, then install the helper with the commands above,
  replacing the file names with `target/release/thinkpad-fan-service`,
  `packaging/sysusers.d/thinkpad-fan.conf`,
  `packaging/systemd/thinkpad-fan.service`,
  `packaging/thinkpad-fan.desktop`, and `assets/logo.svg`.

Linux build dependencies (Debian/Ubuntu package names):

```sh
sudo apt-get install -y \
  libfontconfig-dev \
  libwayland-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  pkg-config
```

## License

This project is licensed under the [GNU General Public License v3.0](LICENSE).
