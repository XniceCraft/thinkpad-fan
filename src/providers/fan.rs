use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, SharedString, Task};

use crate::logic::fan_core::{Command, FanCore, Status};
use crate::logic::smart_curve::{SmartCurve, Target};
use crate::services::fan::{
    Capabilities, FanBackend, FanError, UnavailableBackend, install, probe,
};
use crate::types::fan::{Celsius, FanLevel, LogEntry, Mode, Snapshot};

use self::worker::{Channels, Event};

mod worker;

const DRAIN_INTERVAL: Duration = Duration::from_millis(50);
const NOTICE_CAPACITY: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanNotice {
    Unavailable,
    ReadFailed,
    WriteFailed,
    Unsupported,
}

impl FanNotice {
    pub fn message(self) -> SharedString {
        match self {
            FanNotice::Unavailable => "Fan hardware is not available on this system.",
            FanNotice::ReadFailed => "Could not read the fan hardware.",
            FanNotice::WriteFailed => "Could not change the fan setting.",
            FanNotice::Unsupported => "This fan mode is not supported on this system.",
        }
        .into()
    }

    pub fn from_error(error: &FanError) -> Self {
        match error {
            FanError::Unavailable => FanNotice::Unavailable,
            FanError::Unsupported => FanNotice::Unsupported,
            FanError::Parse => FanNotice::ReadFailed,
            FanError::Io(_) => FanNotice::WriteFailed,
        }
    }
}

#[derive(Clone)]
struct GlobalFan(Entity<FanProvider>);

impl Global for GlobalFan {}

pub struct FanProvider {
    capabilities: Capabilities,
    status: Status,
    channels: Channels,
    sent_commands: u64,
    notices: VecDeque<FanNotice>,
    stop_requested: bool,
    drain_task: Option<Task<()>>,
}

impl FanProvider {
    pub fn init(cx: &mut App, smart_curve: SmartCurve) -> bool {
        let (backend, available): (Arc<dyn FanBackend>, bool) = match probe() {
            Ok(backend) => (Arc::from(backend), true),
            Err(_) => (Arc::new(UnavailableBackend), false),
        };
        install(backend.clone());
        let entity = cx.new(|cx| FanProvider::new(backend, smart_curve, cx));
        cx.set_global(GlobalFan(entity));
        available
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalFan>().0.clone()
    }

    fn new(backend: Arc<dyn FanBackend>, smart_curve: SmartCurve, cx: &mut Context<Self>) -> Self {
        let capabilities = backend
            .capabilities()
            .unwrap_or_else(|_| Capabilities::unavailable());
        let core = FanCore::new(smart_curve);
        let status = core.status();
        let channels = worker::spawn(backend, core);
        let mut this = Self {
            capabilities,
            status,
            channels,
            sent_commands: 0,
            notices: VecDeque::new(),
            stop_requested: false,
            drain_task: None,
        };
        this.start_draining(cx);
        this
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.status.snapshot
    }

    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    pub fn mode(&self) -> Mode {
        self.status.mode
    }

    pub fn smart_level(&self) -> FanLevel {
        self.status
            .smart_target
            .map_or_else(default_level, Target::level)
    }

    pub fn manual_level(&self) -> FanLevel {
        self.status.manual_level
    }

    pub fn session_max(&self) -> Celsius {
        self.status.session_max
    }

    pub fn log(&self) -> &VecDeque<LogEntry> {
        &self.status.log
    }

    pub fn clear_log(&mut self, cx: &mut Context<Self>) {
        self.status.log.clear();
        self.send(Command::ClearLog);
        cx.notify();
    }

    pub fn current_level(&self) -> FanLevel {
        match self.status.mode {
            Mode::Manual => self.status.manual_level,
            Mode::Max => FanLevel::max(),
            Mode::Bios | Mode::Smart => self.smart_level(),
        }
    }

    pub fn hottest(&self) -> Option<Celsius> {
        self.status
            .snapshot
            .sensors
            .iter()
            .map(|sensor| sensor.temperature)
            .max()
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) -> Result<(), FanError> {
        if !self.capabilities.supports(mode) {
            return Err(FanError::Unsupported);
        }
        self.status.mode = mode;
        self.send(Command::SetMode(mode));
        cx.notify();
        Ok(())
    }

    pub fn set_manual_level(
        &mut self,
        level: FanLevel,
        cx: &mut Context<Self>,
    ) -> Result<(), FanError> {
        if !self.capabilities.manual {
            return Err(FanError::Unsupported);
        }
        self.status.manual_level = level;
        self.send(Command::SetManualLevel(level));
        cx.notify();
        Ok(())
    }

    pub fn set_smart_curve(&mut self, curve: SmartCurve, cx: &mut Context<Self>) {
        self.send(Command::SetSmartCurve(curve));
        cx.notify();
    }

    pub fn take_notices(&mut self) -> Vec<FanNotice> {
        self.notices.drain(..).collect()
    }

    pub fn shutdown(&mut self) {
        self.stop();
    }

    fn send(&mut self, command: Command) {
        self.sent_commands = self.sent_commands.saturating_add(1);
        if self.channels.commands.send(command).is_err() {
            self.sent_commands = self.sent_commands.saturating_sub(1);
        }
    }

    fn stop(&mut self) {
        if self.stop_requested {
            return;
        }
        self.stop_requested = true;
        if !self.channels.stop() {
            crate::services::fan::restore_safe();
        }
    }

    fn start_draining(&mut self, cx: &mut Context<Self>) {
        self.drain_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DRAIN_INTERVAL).await;
                if this.update(cx, FanProvider::drain_events).is_err() {
                    break;
                }
            }
        }));
    }

    fn drain_events(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        loop {
            match self.channels.events.try_recv() {
                Ok(Event::Status { status, applied }) => {
                    if applied >= self.sent_commands && status != self.status {
                        self.status = status;
                        changed = true;
                    }
                }
                Ok(Event::Notice(notice)) => {
                    if self.notices.len() == NOTICE_CAPACITY {
                        self.notices.pop_front();
                    }
                    self.notices.push_back(notice);
                    changed = true;
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        if changed {
            cx.notify();
        }
    }
}

impl Drop for FanProvider {
    fn drop(&mut self) {
        self.stop();
    }
}

fn default_level() -> FanLevel {
    FanLevel::new(4).unwrap_or_default()
}
