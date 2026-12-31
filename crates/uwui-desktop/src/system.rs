//! The program's tie to its system (`uwui-system`), which the host turns: its socket watched and read within the
//! loop, its windows named for those of the system's that stand on them, and told closed.

#[cfg(target_os = "linux")]
use std::os::fd::{AsFd, OwnedFd};
#[cfg(target_os = "linux")]
use std::rc::Rc;
use std::time::Duration;

use uwui::host::TargetId;
#[cfg(any(target_os = "linux", windows))]
use uwui_system::System;
use uwui_system::WindowName;
use uwui_windowing::{Happened, Layer, WindowId};
#[cfg(target_os = "linux")]
use uwui_windowing::{SOCKETS, Watched};

use crate::app::Windows;
#[cfg(target_os = "linux")]
use crate::preferences::Followed;

/// Where the host's two sockets stand among those that the layer watches.
#[cfg(target_os = "linux")]
pub(crate) const PREFERENCES: usize = 0;
#[cfg(target_os = "linux")]
pub(crate) const SYSTEM: usize = 1;

/// Linux's bus alone is read within the loop: elsewhere, each window of the system's wakes who waits for it. On both Linux and
/// Windows, the loop has the program answer those of the system that wait for it.
#[derive(Default)]
pub(crate) struct Tied {
    /// None before the application starts, and for a program whose name is not one that a system takes.
    #[cfg(any(target_os = "linux", windows))]
    system: Option<System>,
    /// The socket to watch until the next turn, and whether for writing too: held here, since the tie may leave its own
    /// at any call.
    #[cfg(target_os = "linux")]
    watched: Option<(Rc<OwnedFd>, bool)>,
}

impl Tied {
    /// The tie of the program whose `windows` these are.
    pub(crate) fn of(windows: &Windows) -> Self {
        #[cfg(any(target_os = "linux", windows))]
        return Self {
            system: windows.system().ok(),
            #[cfg(target_os = "linux")]
            watched: None,
        };
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _ = windows;
            Self {}
        }
    }

    /// Reads what the system answered, where what `happened` or the time tells that it may have: before the application's
    /// step, which finds it.
    pub(crate) fn turn(&self, happened: &Happened) {
        #[cfg(target_os = "linux")]
        if let Some(system) = &self.system
            && (happened.watched[SYSTEM] || system.due() == Some(Duration::ZERO))
        {
            system.read();
        }
        #[cfg(not(target_os = "linux"))]
        let _ = happened;
    }

    /// A window of the program's closed, or all as the run ended: what stood on them is taken back.
    pub(crate) fn window_closed(&self) {
        #[cfg(target_os = "linux")]
        if let Some(system) = &self.system {
            system.read();
        }
    }

    /// Names each of `windows` whose name something awaits, its place on the layer given by `on`: at the next turn where the
    /// platform does not have it yet.
    fn name(
        &self,
        windows: &Windows,
        on: impl Fn(TargetId) -> Option<WindowId>,
        layer: &mut Layer<'_>,
    ) {
        for window in windows.iter().filter(|window| window.system.is_awaited()) {
            if let Some(on) = on(window.target())
                && let Some(name) = name_of(layer, on)
            {
                window.system.name(name);
            }
        }
    }

    /// Once a turn's work is done, before its frames, where the run goes on: says what the program has to say to others, gives the
    /// application's `windows` the names that something awaits, each one's place on the layer given by `on`, and keeps what the loop
    /// watches while it waits.
    pub(crate) fn settle(
        &mut self,
        windows: &Windows,
        on: impl Fn(TargetId) -> Option<WindowId>,
        layer: &mut Layer<'_>,
    ) {
        self.name(windows, on, layer);
        #[cfg(any(target_os = "linux", windows))]
        if let Some(system) = &self.system {
            system.speak();
        }
        #[cfg(target_os = "linux")]
        {
            self.watched = self.system.as_ref().and_then(System::watched);
        }
    }

    /// How long from now to the next turn that the tie needs and nothing else asks.
    #[cfg_attr(
        not(any(target_os = "linux", windows)),
        expect(clippy::unused_self, reason = "nothing there asks one")
    )]
    pub(crate) fn due(&self) -> Option<Duration> {
        #[cfg(any(target_os = "linux", windows))]
        return self.system.as_ref().and_then(System::due);
        #[cfg(not(any(target_os = "linux", windows)))]
        None
    }

    #[cfg(target_os = "linux")]
    fn watched(&self) -> Option<Watched<'_>> {
        let (socket, writes) = self.watched.as_ref()?;
        Some((socket.as_fd(), *writes))
    }
}

/// The sockets that the layer watches while the loop waits.
#[cfg(target_os = "linux")]
pub(crate) fn watched<'a>(
    preferences: &'a Followed,
    tied: &'a Tied,
) -> [Option<Watched<'a>>; SOCKETS] {
    let mut watched = [None; SOCKETS];
    watched[PREFERENCES] = preferences.watched();
    watched[SYSTEM] = tied.watched();
    watched
}

/// The name of `window` for the system, none within where it has none; nothing while the platform makes it.
#[cfg(target_os = "linux")]
fn name_of(layer: &mut Layer<'_>, window: WindowId) -> Option<Option<WindowName>> {
    match layer.portal_name(window) {
        std::task::Poll::Ready(name) => Some(name.map(WindowName::Portal)),
        std::task::Poll::Pending => None,
    }
}

/// The name of `window` for the system, none within where it has none.
#[cfg(not(target_os = "linux"))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "Wayland's compositor makes it later"
)]
fn name_of(layer: &mut Layer<'_>, window: WindowId) -> Option<Option<WindowName>> {
    #[cfg(windows)]
    if let Some((_, raw_window_handle::RawWindowHandle::Win32(handle))) = layer.raw_handles(window)
    {
        return Some(Some(WindowName::Handle(handle.hwnd.get())));
    }
    let _ = (layer, window);
    Some(None)
}
