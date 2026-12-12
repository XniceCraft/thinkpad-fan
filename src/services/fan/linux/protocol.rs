use std::io;

use crate::types::fan::{Celsius, FanLevel, Rpm, Sensor, Snapshot};

use super::super::{Capabilities, FanControl, FanError};

const SEPARATOR: char = '\t';
const OK: &str = "OK";
const ERR: &str = "ERR";
const NONE: &str = "none";

pub const fn separator() -> char {
    SEPARATOR
}

pub fn ok_line() -> String {
    OK.to_owned()
}

pub fn format_snapshot(snapshot: &Snapshot) -> String {
    let mut line = format!("{OK}\t{}\t{}", snapshot.fan.value(), snapshot.sensors.len());
    for sensor in &snapshot.sensors {
        line.push(SEPARATOR);
        line.push_str(&sanitize_name(sensor.name.as_ref()));
        line.push(SEPARATOR);
        line.push_str(&sensor.temperature.value().to_string());
    }
    line
}

pub fn parse_snapshot(line: &str) -> Result<Snapshot, FanError> {
    let fields = ok_fields(line)?;
    let fan = parse_field(fields.first().copied())?;
    let count: usize = parse_field(fields.get(1).copied())?;
    let pairs = fields.get(2..).ok_or(FanError::Parse)?;
    if pairs.len() != count.saturating_mul(2) {
        return Err(FanError::Parse);
    }
    let mut sensors = Vec::with_capacity(count);
    for (index, pair) in pairs.chunks(2).enumerate() {
        let name = pair.first().copied().ok_or(FanError::Parse)?;
        let temperature: i16 = parse_field(pair.get(1).copied())?;
        let index = u8::try_from(index + 1).unwrap_or(u8::MAX);
        sensors.push(Sensor {
            index,
            name: name.to_owned().into(),
            temperature: Celsius::new(temperature),
        });
    }
    Ok(Snapshot::new(sensors, Rpm::new(fan)))
}

pub fn format_capabilities(capabilities: Capabilities) -> String {
    format!(
        "{OK}\t{}\t{}\t{}\t{}\t{}",
        capabilities.fans,
        capabilities.sensors,
        flag(capabilities.manual),
        flag(capabilities.auto),
        flag(capabilities.full_speed),
    )
}

pub fn parse_capabilities(line: &str) -> Result<Capabilities, FanError> {
    let fields = ok_fields(line)?;
    if fields.len() != 5 {
        return Err(FanError::Parse);
    }
    Ok(Capabilities {
        fans: parse_field(fields.first().copied())?,
        sensors: parse_field(fields.get(1).copied())?,
        manual: parse_flag(fields.get(2).copied())?,
        auto: parse_flag(fields.get(3).copied())?,
        full_speed: parse_flag(fields.get(4).copied())?,
    })
}

pub fn format_control(control: Option<FanControl>) -> String {
    match control {
        Some(FanControl::Auto) => format!("{OK}\tauto\t0"),
        Some(FanControl::FullSpeed) => format!("{OK}\tfull_speed\t0"),
        Some(FanControl::Manual(level)) => format!("{OK}\tmanual\t{}", level.value()),
        None => format!("{OK}\t{NONE}\t0"),
    }
}

pub fn parse_control(line: &str) -> Result<Option<FanControl>, FanError> {
    let fields = ok_fields(line)?;
    let level: u8 = parse_field(fields.get(1).copied())?;
    match fields.first().copied() {
        Some("auto") => Ok(Some(FanControl::Auto)),
        Some("full_speed") => Ok(Some(FanControl::FullSpeed)),
        Some("manual") => FanLevel::new(level)
            .map(|level| Some(FanControl::Manual(level)))
            .ok_or(FanError::Parse),
        Some(NONE) => Ok(None),
        _ => Err(FanError::Parse),
    }
}

pub fn parse_unit(line: &str) -> Result<(), FanError> {
    if line == OK {
        Ok(())
    } else {
        Err(error_from_line(line))
    }
}

pub fn parse_set_level(request: &str) -> Option<FanLevel> {
    let (_, value) = request.split_once(SEPARATOR)?;
    FanLevel::new(value.parse().ok()?)
}

pub fn error_line(error: &FanError) -> String {
    format!("{ERR}\t{}", error_token(error))
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if matches!(ch, '\t' | '\r' | '\n') {
                ' '
            } else {
                ch
            }
        })
        .collect()
}

fn flag(value: bool) -> u8 {
    u8::from(value)
}

fn parse_flag(token: Option<&str>) -> Result<bool, FanError> {
    match token {
        Some("1") => Ok(true),
        Some("0") => Ok(false),
        _ => Err(FanError::Parse),
    }
}

fn parse_field<T>(token: Option<&str>) -> Result<T, FanError>
where
    T: std::str::FromStr,
{
    token
        .ok_or(FanError::Parse)?
        .parse::<T>()
        .map_err(|_| FanError::Parse)
}

fn ok_fields(line: &str) -> Result<Vec<&str>, FanError> {
    let mut fields = line.split(SEPARATOR);
    match fields.next() {
        Some(OK) => Ok(fields.collect()),
        _ => Err(error_from_line(line)),
    }
}

fn error_from_line(line: &str) -> FanError {
    let mut fields = line.split(SEPARATOR);
    if fields.next() == Some(ERR) {
        error_from_token(fields.next())
    } else {
        FanError::Parse
    }
}

fn error_token(error: &FanError) -> &'static str {
    match error {
        FanError::Unavailable => "unavailable",
        FanError::Unsupported => "unsupported",
        FanError::Parse => "parse",
        FanError::Io(_) => "io",
    }
}

fn error_from_token(token: Option<&str>) -> FanError {
    match token {
        Some("unavailable") => FanError::Unavailable,
        Some("unsupported") => FanError::Unsupported,
        Some("io") => FanError::Io(io::Error::other("helper reported an io error")),
        _ => FanError::Parse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> Snapshot {
        Snapshot::new(
            vec![
                Sensor {
                    index: 1,
                    name: "Package id 0".into(),
                    temperature: Celsius::new(56),
                },
                Sensor {
                    index: 2,
                    name: "Core\t0".into(),
                    temperature: Celsius::new(48),
                },
            ],
            Rpm::new(4200),
        )
    }

    #[test]
    fn snapshot_round_trips_with_sanitized_name() {
        let line = format_snapshot(&snapshot());
        let parsed = parse_snapshot(&line).unwrap_or_else(|_| panic!("expected snapshot"));

        assert_eq!(parsed.fan.value(), 4200);
        assert_eq!(parsed.sensors.len(), 2);
        assert_eq!(parsed.sensors[0].name.as_ref(), "Package id 0");
        assert_eq!(parsed.sensors[0].temperature.value(), 56);
        assert_eq!(parsed.sensors[1].name.as_ref(), "Core 0");
        assert_eq!(parsed.sensors[1].temperature.value(), 48);
    }

    #[test]
    fn snapshot_count_mismatch_is_parse_error() {
        assert!(matches!(
            parse_snapshot("OK\t4200\t3\tCore 0\t48"),
            Err(FanError::Parse)
        ));
        assert!(matches!(parse_snapshot("OK\t4200"), Err(FanError::Parse)));
        assert!(matches!(
            parse_snapshot("OK\tloud\t0"),
            Err(FanError::Parse)
        ));
    }

    #[test]
    fn error_tokens_map_back_to_variants() {
        assert!(matches!(
            parse_unit(&error_line(&FanError::Unavailable)),
            Err(FanError::Unavailable)
        ));
        assert!(matches!(
            parse_unit(&error_line(&FanError::Unsupported)),
            Err(FanError::Unsupported)
        ));
        assert!(matches!(
            parse_unit(&error_line(&FanError::Parse)),
            Err(FanError::Parse)
        ));
        assert!(matches!(
            parse_unit(&error_line(&FanError::Io(io::Error::other("x")))),
            Err(FanError::Io(_))
        ));
        assert!(matches!(parse_unit("ERR\tbogus"), Err(FanError::Parse)));
        assert!(matches!(parse_unit("garbage"), Err(FanError::Parse)));
        assert_eq!(parse_unit("OK").ok(), Some(()));
    }

    #[test]
    fn capabilities_round_trip() {
        let capabilities = Capabilities {
            fans: 1,
            sensors: 9,
            manual: true,
            auto: true,
            full_speed: false,
        };
        let parsed = parse_capabilities(&format_capabilities(capabilities))
            .unwrap_or_else(|_| panic!("capabilities"));

        assert_eq!(parsed, capabilities);
        assert!(matches!(
            parse_capabilities("OK\t1\t9\t2\t1\t0"),
            Err(FanError::Parse)
        ));
        assert!(matches!(
            parse_capabilities("OK\t1\t9\t1\t1"),
            Err(FanError::Parse)
        ));
    }

    #[test]
    fn control_round_trips_each_variant() {
        let manual = FanLevel::new(3).unwrap_or_else(|| panic!("level"));
        assert_eq!(
            parse_control(&format_control(Some(FanControl::Auto)))
                .ok()
                .flatten(),
            Some(FanControl::Auto)
        );
        assert_eq!(
            parse_control(&format_control(Some(FanControl::FullSpeed)))
                .ok()
                .flatten(),
            Some(FanControl::FullSpeed)
        );
        assert_eq!(
            parse_control(&format_control(Some(FanControl::Manual(manual))))
                .ok()
                .flatten(),
            Some(FanControl::Manual(manual))
        );
        assert_eq!(parse_control(&format_control(None)).ok().flatten(), None);
        assert!(matches!(
            parse_control("OK\tmanual\t9"),
            Err(FanError::Parse)
        ));
    }

    #[test]
    fn set_level_request_parses_valid_level_only() {
        assert_eq!(
            parse_set_level("set_level\t4").map(FanLevel::value),
            Some(4)
        );
        assert_eq!(parse_set_level("set_level\t8"), None);
        assert_eq!(parse_set_level("set_level\tloud"), None);
        assert_eq!(parse_set_level("set_level"), None);
        assert_eq!(parse_set_level("set_auto"), None);
    }

    #[test]
    fn wire_constants_are_stable() {
        assert_eq!(separator(), '\t');
        assert_eq!(ok_line(), "OK");
    }
}
