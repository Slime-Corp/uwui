//! What stands between a window and other programs: what brings it to the front, `xdg_activation_v1`,
//! with a token of the layer's own or one that another program gave; and its name for them,
//! which `xdg_foreign` exports.

use std::task::Poll;

use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::activation::v1::client::{xdg_activation_token_v1, xdg_activation_v1};
use wayland_protocols::xdg::foreign::zv2::client::{zxdg_exported_v2, zxdg_exporter_v2};

use super::names::named;
use super::protocol::Told;
use super::{Globals, Objects, Platform};
use crate::{Activation, WindowId};

impl Platform {
    /// The window's name for another program, asked of the compositor at the first need
    /// ([`crate::Layer::portal_name`]).
    pub(super) fn exported_name(&mut self, window: WindowId) -> Poll<Option<String>> {
        let given = self
            .told
            .window_mut(window)
            .and_then(|told| told.exported.as_ref());
        if let Some(handle) = given {
            return Poll::Ready(Some(format!("wayland:{handle}")));
        }
        let (Some(exporter), Some(at)) = (
            &self.globals.exporter,
            self.windows.iter().position(|each| each.id == window),
        ) else {
            tracing::info!(
                "the compositor gives no zxdg_exporter_v2: the desktop places its windows alone"
            );
            return Poll::Ready(None);
        };
        let objects = &mut self.windows[at].objects;
        if objects.exported.is_none() {
            objects.exported =
                Some(exporter.export_toplevel(&objects.surface, &self.handle, window));
        }
        Poll::Pending
    }

    /// Activates the window with the token that another program gave; else asks the compositor for one,
    /// which comes back to the loop (`Told::tokens`): bringing the window to the front names the person's
    /// last press, asking for attention names none.
    pub(super) fn activate_window(&mut self, window: WindowId, activation: Activation) {
        let Some(manager) = &self.globals.activation else {
            // Told once: the next requests do nothing as well.
            static TOLD: std::sync::Once = std::sync::Once::new();
            TOLD.call_once(|| {
                tracing::info!(
                    "the compositor gives no xdg_activation_v1: the windows' requests do nothing"
                );
            });
            return;
        };
        let Some(window) = self.window(window) else {
            return;
        };
        if let Activation::FrontBy(token) = activation {
            manager.activate(named(&token), &window.objects.surface);
            return;
        }
        let token = manager.get_activation_token(&self.handle, window.id);
        if activation == Activation::Front
            && let (Some(serial), Some(seat)) = (self.told.serial, &self.told.seat)
        {
            token.set_serial(serial, &seat.proxy);
        }
        token.set_app_id(window.app_id.clone());
        token.set_surface(&window.objects.surface);
        token.commit();
    }
}

/// Activates the window with the token that started the program, if the environment holds one:
/// the launcher that started it lets it take the focus so. The variable stays set: a token is
/// spent once, so a program that the application starts in turn and that reads it is refused.
pub(super) fn activate_at_start(globals: &Globals, objects: &Objects) {
    let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return;
    }
    match &globals.activation {
        Some(activation) => activation.activate(named(&token), &objects.surface),
        None => tracing::info!(
            "the compositor gives no xdg_activation_v1: the start's token goes unused"
        ),
    }
}

delegate_noop!(Told: ignore xdg_activation_v1::XdgActivationV1);
delegate_noop!(Told: ignore zxdg_exporter_v2::ZxdgExporterV2);

/// Each token's data: the window that it activates.
impl Dispatch<xdg_activation_token_v1::XdgActivationTokenV1, WindowId> for Told {
    fn event(
        told: &mut Self,
        token: &xdg_activation_token_v1::XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        window: &WindowId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token: given } = event {
            told.tokens.push((*window, given));
            token.destroy();
        }
    }
}

/// Each exported window's data: which it is.
impl Dispatch<zxdg_exported_v2::ZxdgExportedV2, WindowId> for Told {
    fn event(
        told: &mut Self,
        _: &zxdg_exported_v2::ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        window: &WindowId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event
            && let Some(told) = told.window_mut(*window)
        {
            told.exported = Some(handle);
        }
    }
}
