# Linux setup

Fan writes need root (`/sys/class/hwmon/*/pwm1`, `pwm1_enable`, `fan_watchdog`).
The GUI never runs as root: `thinkpad-fan-service` owns the hardware and the GUI
talks to it over `/run/thinkpad-fan/service.sock`. Reads work without the service,
but changing the fan mode requires it.

## Install

```sh
sudo install -Dm755 target/release/thinkpad-fan-service /usr/lib/thinkpad-fan/thinkpad-fan-service
sudo install -Dm644 packaging/sysusers.d/thinkpad-fan.conf /etc/sysusers.d/thinkpad-fan.conf
sudo install -Dm644 packaging/systemd/thinkpad-fan.service /etc/systemd/system/thinkpad-fan.service
sudo systemd-sysusers
sudo systemctl daemon-reload
sudo systemctl enable --now thinkpad-fan
```

Allow your user to reach the socket, then log back in:

```sh
sudo usermod -aG thinkpad-fan "$USER"
```

Run the GUI as your normal user — no `sudo`, no `sudo -E`:

```sh
./thinkpad-fan
```

## Notes

- `/run/thinkpad-fan` is created by the unit (`RuntimeDirectory`); the socket is
  `root:thinkpad-fan` with mode `0660`.
- If the service is not running, the GUI falls back to direct sysfs access, which
  only works when the GUI itself runs as root.
- Stopping the GUI restores BIOS fan control before exiting. If the GUI dies
  unexpectedly, the kernel fan watchdog returns control to the BIOS.
