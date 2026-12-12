use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::logic::fan_core::{Action, Command, FanCore, Reading, Status, Write};
use crate::services::fan::FanBackend;

use super::FanNotice;

const TICK: Duration = Duration::from_secs(1);

pub(crate) enum Event {
    Status { status: Status, applied: u64 },
    Notice(FanNotice),
}

pub(crate) struct Channels {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
    worker: Option<JoinHandle<()>>,
}

impl Channels {
    pub fn stop(&mut self) -> bool {
        let Some(worker) = self.worker.take() else {
            return true;
        };
        let _ = self.commands.send(Command::Stop);
        let joined = worker.join();
        if joined.is_err() {
            crate::debug_log!("fan: worker panicked during shutdown");
        }
        joined.is_ok()
    }
}

pub(crate) fn spawn(backend: Arc<dyn FanBackend>, core: FanCore) -> Channels {
    let (commands, command_receiver) = channel();
    let (event_sender, events) = channel();
    let worker = thread::spawn(move || run(&backend, core, &command_receiver, &event_sender));
    Channels {
        commands,
        events,
        worker: Some(worker),
    }
}

fn run(
    backend: &Arc<dyn FanBackend>,
    mut core: FanCore,
    commands: &Receiver<Command>,
    events: &Sender<Event>,
) {
    let mut applied = 0_u64;
    let mut next_tick = Instant::now();
    loop {
        let now = Instant::now();
        if now >= next_tick {
            drain_debug(&mut core);
            let reading = match backend.read() {
                Ok(snapshot) => Reading::Fresh(snapshot),
                Err(_) => Reading::Failed,
            };
            let writes = core.apply_reading(reading);
            run_writes(backend, &mut core, events, writes);
            if !send_status(events, &core, applied) {
                backend.restore_safe();
                return;
            }
            next_tick = next_tick
                .checked_add(TICK)
                .filter(|deadline| *deadline > now)
                .unwrap_or_else(|| now + TICK);
        }

        let wait = next_tick.saturating_duration_since(Instant::now());
        match commands.recv_timeout(wait) {
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => {
                backend.restore_safe();
                return;
            }
            Ok(command) => {
                applied = applied.saturating_add(1);
                drain_debug(&mut core);
                let writes = core.apply_command(command);
                run_writes(backend, &mut core, events, writes);
                if !send_status(events, &core, applied) {
                    backend.restore_safe();
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn run_writes(
    backend: &Arc<dyn FanBackend>,
    core: &mut FanCore,
    events: &Sender<Event>,
    writes: Vec<Write>,
) {
    let mut pending: VecDeque<Write> = writes.into();
    while let Some(write) = pending.pop_front() {
        match execute(backend, write.action) {
            Ok(()) => core.write_succeeded(write),
            Err(error) => {
                crate::debug_log!("fan: write failed: {error}");
                let _ = events.send(Event::Notice(FanNotice::from_error(&error)));
                pending.extend(core.write_failed(write));
            }
        }
    }
}

fn execute(
    backend: &Arc<dyn FanBackend>,
    action: Action,
) -> Result<(), crate::services::fan::FanError> {
    match action {
        Action::SetAuto => backend.set_auto(),
        Action::SetLevel(level) => backend.set_level(level),
        Action::SetFullSpeed => backend.set_full_speed(),
        Action::RestoreSafe => {
            backend.restore_safe();
            Ok(())
        }
    }
}

fn send_status(events: &Sender<Event>, core: &FanCore, applied: u64) -> bool {
    events
        .send(Event::Status {
            status: core.status(),
            applied,
        })
        .is_ok()
}

fn drain_debug(core: &mut FanCore) {
    for message in crate::debug::drain() {
        core.push_debug(message);
    }
}
