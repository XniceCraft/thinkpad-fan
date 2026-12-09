# PLAN: ThinkPad fan control backend (Linux and Windows)

## 1. Approach

- Keep the existing Rust + GPUI app. **No Tauri, no separate UI.**
- Add a backend behind a small trait, a provider that the pages read, and pure logic in `lib/`.
- Start without a daemon (YAGNI). Linux gets unprivileged access through a udev rule; Windows access is decided in Phase 0.
- Every phase ends with `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo check`. Nothing is run with `cargo run` unless you ask.

## 2. Proposed layout (follows `stack.md`)

```text
src/
  types/
    fan.rs                 Celsius, Rpm, FanLevel(0..=7), Mode, Sensor, Snapshot, LogEntry
  lib/
    smart_curve.rs         steps + hysteresis, pure function
    failsafe.rs            hard limit and read-failure policy, pure
  services/                needs your OK (see section 8)
    fan.rs                 FanBackend trait, FanError, probe
    fan/
      linux.rs             hwmon + procfs backend, root path injectable
      windows.rs           EC protocol over a PortIo trait
      windows/
        pawnio.rs          PortIo adapter for PawnIO (depends on the unsafe decision)
  providers/
    fan.rs                 global entity: Snapshot, Mode, log, poll loop, actions
  actions.rs               add set-mode / set-manual-level actions
```

No `mod.rs`. Types use newtypes and enums per `rust.md`; errors use `thiserror` per module.

```rust
trait FanBackend {
    fn capabilities(&self) -> Result<Capabilities, FanError>;
    fn read(&self) -> Result<Snapshot, FanError>;
    fn set_auto(&self) -> Result<(), FanError>;
    fn set_level(&self, level: FanLevel) -> Result<(), FanError>;
    fn set_full_speed(&self) -> Result<(), FanError>;
    fn restore_safe(&self);
}
```

## 3. Phases

### Phase 0: Reconnaissance (read-only, no code in the repo)
- Record model, number of fans, sensor count.
- Linux: confirm `fan_control=1`, dump hwmon files, try `pwm1_enable` 0, 1, 2 and note which are rejected.
- Windows: install PawnIO (Official), check the `LpcThinkpadEC` module loads, read-only EC dump `0x00` to `0xFF`; confirm `0x2F`, `0x84`/`0x85`, temperature registers and the second fan.
- Decide: can PawnIO be used without administrator rights, and how Windows is protected after a crash (section 6).
- **Done when:** a register and sysfs table for your model exists and the open questions in section 8 are answered.

### Phase 1: Domain types and pure logic
- `types/fan.rs`: newtypes and enums above, `Snapshot` with up to 16 sensors and 1 or 2 fan RPMs.
- `lib/smart_curve.rs`: temperature to level with hysteresis; `lib/failsafe.rs`: hard limit (default 90 °C, release 5 °C lower) and consecutive read-failure rule.
- **Tests (`#[cfg(test)]`):** `maps_temperature_to_level`, `holds_level_inside_hysteresis_band`, `forces_full_speed_above_limit`, `reverts_to_auto_after_repeated_read_failures`, `rejects_level_above_seven`.

### Phase 2: Linux backend
- `services/fan/linux.rs`: find hwmon by name `thinkpad`, read RPMs and sensors, write `pwm1_enable` and `pwm1` with the documented safe start sequence, arm `fan_watchdog` at about 3x the poll interval.
- Treat `ENXIO` and `-128` as "inactive sensor"; map `EINVAL` on modes 0 or 2 into capability flags so the UI can disable that tile.
- Constructor takes the sysfs root so tests can use a temp directory.
- Docs (not code): the udev rule that grants a group write access to `pwm1`, `pwm1_enable` and `fan_watchdog`, and the modprobe line.
- **Tests:** parse a fake hwmon tree, level to PWM round trip, rejected-mode handling, missing second fan.

### Phase 3: Fan provider and UI binding
- `providers/fan.rs`: global entity holding `Snapshot`, current `Mode`, session max CPU temperature, and a bounded list of `LogEntry`.
- Poll loop every 2 s: blocking reads in `cx.background_spawn`, state updates on the UI thread, `cx.notify()` after each change, `Task` stored in the provider.
- Actions in `actions.rs`: set mode, set manual level. Smart mode asks `smart_curve` each tick and writes only when the level changes; each change adds a log entry like the ones in the current Log panel.
- Bind the existing pages to the provider (CPU temp, max, Fan 1/2, level and bar, sensors Active/All, log, mode tiles, Manual field). Map backend errors to notifications in the view, never raw error text.
- On app quit and on any provider error path, call `restore_safe()`.
- **Tests:** `#[gpui::test]` with a fake backend: mode switch writes the right call, session max only grows, failsafe overrides Smart, quit calls `restore_safe`.

### Phase 4: Windows backend
- `services/fan/windows.rs`: ACPI EC read/write protocol (command `0x80`/`0x81`, wait for the input/output buffer flags, address, data) over a `PortIo` trait on ports `0x1604` and `0x1600`, with timeouts and a bounded retry. Take the `Access_EC` mutex around each transaction.
- Register map from Phase 0 only; fan write path limited to level 0 to 7, full-speed and auto values confirmed on your model.
- `windows/pawnio.rs`: `PortIo` implementation loading `LpcThinkpadEC`. Blocked until the `unsafe` and crate decisions in section 8.
- Optional TVicPort adapter only if PawnIO fails on a target model.
- **Tests:** EC protocol against a fake `PortIo` (normal read/write, stuck buffer flag, timeout, level out of range).

### Phase 5: Hardware validation
- All four modes on your laptop on both OSes; confirm the tachometer settles after Max; leave the machine under load for several hours.
- Linux: kill the app and confirm the kernel watchdog returns the fan to automatic. Windows: verify the crash protection chosen in Phase 0.
- Test on a second ThinkPad model if available.

## 4. Mode behaviour (summary)

| Mode | Linux | Windows (EC `0x2F`, confirm in Phase 0) |
|---|---|---|
| BIOS | `pwm1_enable=2` | EC automatic value |
| Smart | `pwm1_enable=1`, level from curve | level 0..7 from curve |
| Max | `pwm1_enable=0` | full-speed bit |
| Manual | `pwm1_enable=1`, fixed level | fixed level 0..7 |

## 5. Failsafes (all modes except BIOS)

1. Any monitored sensor at or above the hard limit forces full speed until it falls 5 °C below it.
2. Repeated read failures revert to BIOS.
3. Level 0 is refused while the CPU is above a low-temperature threshold.
4. App exit, panic path and suspend call `restore_safe()`.
5. Linux arms the kernel watchdog; after resume from sleep the current mode is applied again.
6. Startup refuses to take control if another fan controller is detected.

## 6. Risks

| Risk | Mitigation |
|---|---|
| Wrong EC register map damages cooling | Read-only probe first; write only confirmed registers; failsafes above |
| EC hang from bad timing or unsafe calls | Plain register protocol only; timeouts; no firmware functions beyond it |
| Windows crash leaves fan at a low level | Decision in Phase 0: tiny watchdog helper or service, or restrict Windows to modes that fail safe |
| Full-speed or auto unsupported on a model | Capability probe; disable that tile |
| Stale RPM after mode change | Show a settling state for up to 2 minutes |
| Second fan not independently controllable | One shared level; show both RPMs |
| `unsafe_code = "forbid"` blocks driver FFI | Needs your decision (section 8) |

## 7. Out of scope unless you ask

Daemon or service, system tray, installer or packaging, auto-update, `TPFanControl.ini` import, per-fan control, new UI work.

## 8. Decisions I need from you

1. **Unsafe:** Windows FFI to PawnIO needs `unsafe`, but `Cargo.toml` forbids it. Options: allow a narrowly scoped exception in the Windows adapter, or put the adapter in a small separate crate or helper process.
2. **Crates:** which of these may I add: a Windows API crate or `libloading` for PawnIO; `serde` + `toml` for persisted settings (only if you want settings saved).
3. **`services/` directory:** is hardware code allowed there (per `stack.md` it needs your request)?
4. **Windows crash protection:** helper process or service, or something else?
5. **Linux privileges:** is a udev rule acceptable, or do you want a privileged helper?
6. **Manual field:** editable only while the Manual tile is selected, or always disabled as in the mockup?
7. Your **ThinkPad model**, and whether `fan_control=1` is already set.
