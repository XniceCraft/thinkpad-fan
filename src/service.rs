#[cfg(target_os = "linux")]
fn main() {
    thinkpad_fan::debug::init();
    if let Err(error) = thinkpad_fan::services::fan::serve() {
        eprintln!("thinkpad-fan-service: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
