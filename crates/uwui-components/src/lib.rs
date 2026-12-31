//! uwui's widgets, each written on [the contract](uwui::behaviour) that any crate's are: a function that
//! gives an [`Element`](uwui::tree::Element), with nothing that a program's own widget lacks.
//!
//! A program that names them in its style sheets declares [`KINDS`] before it gives them.

use uwui::behaviour::KindSpec;

mod check_box;

pub use check_box::{CHECK_BOX, check_box};

/// The kinds that style sheets name, for [`Ui::declare_kinds`](uwui::tree::Ui::declare_kinds) or the look of
/// a host.
pub const KINDS: &[&KindSpec] = &[&CHECK_BOX];
