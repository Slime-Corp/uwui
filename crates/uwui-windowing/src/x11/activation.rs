//! A window brought to the front, or marked as asking for attention, by the extended window manager
//! hints' messages; and the starts that other programs began, told ended as the startup notification's
//! specification asks, whose ids tell the time of the press.

use x11rb::protocol::xproto::{self, ClientMessageEvent, ConnectionExt as _, EventMask};

use super::{FROM_APPLICATION, Platform, STATE_ADD};
use crate::{Activation, WindowId};

impl Platform {
    pub(super) fn activate_window(&mut self, window: WindowId, activation: Activation) {
        let Some(window) = self.window(window).map(|window| window.window) else {
            return;
        };
        match activation {
            Activation::Front => self.tell_window_manager(
                window,
                self.atoms._NET_ACTIVE_WINDOW,
                [FROM_APPLICATION, self.last_press, 0, 0, 0],
            ),
            Activation::FrontBy(id) => {
                let time = startup_time(&id).unwrap_or(self.last_press);
                self.tell_window_manager(
                    window,
                    self.atoms._NET_ACTIVE_WINDOW,
                    [FROM_APPLICATION, time, 0, 0, 0],
                );
                // The launcher waits for the start that it began, whose program already ran.
                self.started(window, &id);
            }
            Activation::Attention => self.tell_window_manager(
                window,
                self.atoms._NET_WM_STATE,
                [
                    STATE_ADD,
                    self.atoms._NET_WM_STATE_DEMANDS_ATTENTION,
                    0,
                    FROM_APPLICATION,
                    0,
                ],
            ),
        }
    }

    /// Tells the launcher that began the start `id`, through the startup notification's message, that
    /// it ended with `window`; nothing without an id. The environment's variable stays set, as on
    /// Wayland.
    pub(super) fn started(&mut self, window: xproto::Window, id: &str) {
        if id.is_empty() {
            return;
        }
        let message = startup_removal(id);
        for (index, chunk) in message.chunks(20).enumerate() {
            let mut data = [0_u8; 20];
            data[..chunk.len()].copy_from_slice(chunk);
            let kind = if index == 0 {
                self.atoms._NET_STARTUP_INFO_BEGIN
            } else {
                self.atoms._NET_STARTUP_INFO
            };
            let event = ClientMessageEvent::new(8, window, kind, data);
            let _ = self
                .connection
                .send_event(false, self.root, EventMask::PROPERTY_CHANGE, event);
        }
    }
}

/// The startup notification's message that ends the start `id`, ended by a zero: its value
/// quoted, its quotes and backslashes escaped, as the specification asks.
fn startup_removal(id: &str) -> Vec<u8> {
    let mut quoted = String::with_capacity(id.len() + 2);
    quoted.push('"');
    for character in id.chars() {
        if character == '"' || character == '\\' {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    let mut message = format!("remove: ID={quoted}").into_bytes();
    message.push(0);
    message
}

/// The server's time of the person's action that began the start `id`, which it ends with, as the
/// startup notification's specification asks: `_TIME` and the time in decimal.
fn startup_time(id: &str) -> Option<u32> {
    let (_, time) = id.rsplit_once("_TIME")?;
    time.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_startup_message_quotes_its_id() {
        assert_eq!(
            startup_removal("app-1_TIME42"),
            b"remove: ID=\"app-1_TIME42\"\0".to_vec()
        );
        assert_eq!(
            startup_removal("a \"b\" \\c"),
            b"remove: ID=\"a \\\"b\\\" \\\\c\"\0".to_vec()
        );
    }

    #[test]
    fn a_start_tells_the_time_of_the_press_that_began_it() {
        assert_eq!(startup_time("launcher-7-host_TIME4242"), Some(4242));
        assert_eq!(startup_time("a_TIME1_b_TIME2"), Some(2));
        for without in ["", "app", "app_TIME", "app_TIMEx", "app_TIME99999999999"] {
            assert_eq!(startup_time(without), None, "{without}");
        }
    }
}
