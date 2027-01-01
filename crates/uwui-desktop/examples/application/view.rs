//! What the application's windows show: views that run once, whose closures follow [`Shown`].

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::signals::{Signal, SignalList};
use uwui::style::{Align, Dimension, FlexDirection, Justify, Sides, StyleBuilder};
use uwui::tree::{
    Along, Children, Element, ElementId, ItemMark, Layer, Place, Role, RootSettings, Side, Ui,
};
use uwui_system::ActivationToken;

/// The height of the list's rows, in logical pixels.
const ROW: f32 = 28.0;

/// What the windows show, and what their buttons ask of the step: handles, copied where they are used.
#[derive(Clone, Copy)]
pub struct Shown {
    /// The list's names, each under its place: a row is added and removed at the end alone.
    pub rows: SignalList<usize, String>,
    /// The text of the bar's field, which names the next row.
    pub name: Signal<String>,
    /// The line of the person's preferences.
    pub preferences: Signal<String>,
    /// Whether the bar of progress without a share shows, with `spin`.
    pub spinning: Signal<bool>,
    /// Whether the fields `secret` and `notes` show, with `fields`.
    pub fields: Signal<bool>,
    /// The dialog's root, while it is open.
    pub dialog: Signal<Option<ElementId>>,
    /// The windows whose button *Close* was pressed, which the step closes.
    pub closing: Signal<Vec<TargetId>>,
    /// The menu of the button *File*, once it opened: gone since, where the person left it.
    pub file_menu: Signal<Option<ElementId>>,
    /// Whether *Open…* was pressed, which the step answers.
    pub file_asked: Signal<bool>,
    /// Why the system chose no file, which the step says in a notification.
    pub refused: Signal<Option<String>>,
    /// What lets a window come to the front for another start of the program, a notification of the system's or the icon in the
    /// tray pressed, which the step gives the host.
    pub called: Signal<Option<ActivationToken>>,
    /// Whether the person quits by the icon's menu, which the step answers.
    pub quits: Signal<bool>,
    /// Whether *Agents* was pressed, which the step answers.
    #[cfg(feature = "agents")]
    pub agents_asked: Signal<bool>,
}

impl Shown {
    /// What shows at first. It lasts as long as `ui`, whichever windows close.
    pub fn new(ui: &Ui) -> Self {
        ui.in_scope(|| Self {
            rows: SignalList::new((0..40).map(|row| (row, format!("Row {}", row + 1)))),
            name: Signal::new(String::new()),
            preferences: Signal::new(String::new()),
            spinning: Signal::new(false),
            fields: Signal::new(false),
            dialog: Signal::new(None),
            closing: Signal::new(Vec::new()),
            file_menu: Signal::new(None),
            file_asked: Signal::new(false),
            refused: Signal::new(None),
            called: Signal::new(None),
            quits: Signal::new(false),
            #[cfg(feature = "agents")]
            agents_asked: Signal::new(false),
        })
    }

    /// Opens the dialog, a modal root over the first window, unless it is open.
    fn open_dialog(self, ui: &mut Ui) {
        if self.dialog.get().is_some() {
            return;
        }
        let settings = RootSettings::on(TargetId::MAIN).modal();
        let root = ui.add_root("dialog", settings, |s| s.direction(FlexDirection::Column));
        ui.view(root, |children| dialog(children, self));
        self.dialog.set(Some(root));
    }

    /// Opens the menu of `button`, or closes it where it is open.
    fn toggle_file_menu(self, ui: &mut Ui, button: ElementId) {
        if let Some(open) = self.file_menu.get().filter(|&menu| ui.rect(menu).is_some()) {
            ui.remove(open);
            return;
        }
        let place = Place::Beside {
            element: button,
            side: Side::Below,
            along: Along::Start,
        };
        let layer = ui.open_layer("file menu", Layer::new(place).dismiss(), |s| s);
        ui.view(layer, |children| {
            let menu = Element::menu().style(|s| s.direction(FlexDirection::Column));
            children.add("items", menu.named("File"), |children| {
                let open = Element::menu_item("Open…", "", ItemMark::None)
                    .on_press(move |_| self.file_asked.set(true));
                children.add("open", open, |_| {});
            });
        });
        self.file_menu.set(Some(layer));
    }

    /// Closes the dialog, if it is open: the focus goes back to what held it.
    pub fn close_dialog(self, ui: &mut Ui) {
        if let Some(root) = self.dialog.get() {
            ui.remove(root);
            self.dialog.set(None);
        }
    }
}

/// The first window: its bar, the fields once they show, its list, and the line of the preferences.
pub fn main(children: &mut Children<'_>, shown: Shown) {
    let window = Element::container()
        .style(|s| {
            s.direction(FlexDirection::Column)
                .grow(1.0)
                .min_height(Dimension::Pixels(0.0))
        })
        .class("window");
    let added = Signal::new(0_usize);
    children.live("window", window, move |children| {
        bar(children, shown, added);
        if shown.fields.get() {
            fields(children);
        }
        let panel = Element::container()
            .style(|s| s.grow(1.0).min_height(Dimension::Pixels(0.0)).padding(12.0))
            .class("panel");
        children.add("panel", panel, |children| list(children, shown.rows));
        let line = Element::container()
            .style(|s| s.padding(Sides::symmetric(12.0, 6.0)))
            .class("bar");
        children.add("preferences", line, |children| {
            let said = Element::label(move || shown.preferences.get());
            children.add("said", said, |_| {});
        });
    });
}

/// The bar: its buttons and its field. `added` counts the rows that *Add* made.
fn bar(children: &mut Children<'_>, shown: Shown, added: Signal<usize>) {
    let bar = Element::container()
        .style(|s| {
            s.height(Dimension::Pixels(44.0))
                .padding(Sides::symmetric(12.0, 8.0))
                .column_gap(8.0)
                .align_items(Align::Center)
        })
        .class("bar")
        .role(Role::Toolbar)
        .named("bar");
    let Shown { rows, name, .. } = shown;
    children.live("bar", bar, move |children| {
        let button = |label| Element::button(label).style(|s| sized(s, 88.0, 28.0));
        let add = button("Add").on_press(move |_| {
            added.update(|added| *added += 1);
            let row = match name.get().trim() {
                "" => format!("Added {}", added.get()),
                name => name.to_owned(),
            };
            println!("added {row}");
            rows.push(rows.len(), row);
        });
        children.add("add", add, |_| {});
        let remove = button("Remove").on_press(move |_| {
            if let Some(last) = rows.len().checked_sub(1) {
                rows.remove(&last);
            }
        });
        children.add("remove", remove, |_| {});
        let field = Element::text_field(move || name.get())
            .style(|s| sized(s, 200.0, 28.0))
            .named("name")
            .on_action(move |_, action| {
                if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                    name.set(text.clone());
                }
            });
        children.add("name", field, |_| {});
        let about = button("About").on_press(move |ui| shown.open_dialog(ui));
        children.add("about", about, |_| {});
        #[cfg(feature = "agents")]
        {
            // Listening is the person's choice alone: an agent's press of it does nothing.
            let agents = button("Agents").on_action(move |_, action| {
                if matches!(action.kind, ActionKind::Press) && !action.origin.is_agent() {
                    shown.agents_asked.set(true);
                }
            });
            children.add("agents", agents, |_| {});
        }
        // Its menu asks for one of the system's windows, over this one.
        let file = Element::button("File")
            .style(|s| sized(s, 64.0, 28.0))
            .on_action(move |ui, action| {
                if let (ActionKind::Press, Some(button)) = (&action.kind, action.element) {
                    shown.toggle_file_menu(ui, button);
                }
            });
        children.add("file", file, |_| {});
        if shown.spinning.get() {
            progress(children);
        }
    });
}

/// The row of the fields `secret` and `notes`.
fn fields(children: &mut Children<'_>) {
    let row = Element::container()
        .style(|s| s.padding(12.0).column_gap(8.0))
        .class("bar");
    children.add("fields", row, |children| {
        let secret = Element::secret_field("").style(|s| sized(s, 200.0, 28.0));
        children.add("secret", secret.named("secret"), |_| {});
        let notes = Element::text_area("").style(|s| sized(s, 300.0, 64.0));
        children.add("notes", notes.named("notes"), |_| {});
    });
}

/// The list, which builds the rows that show.
fn list(children: &mut Children<'_>, rows: SignalList<usize, String>) {
    let list = Element::list(move || rows.len(), ROW).style(|s| s.grow(1.0));
    children.live("list", list, move |children| {
        for row in children.rows() {
            let line = Element::container()
                .style(|s| s.grow(1.0).padding_start(8.0).align_items(Align::Center));
            children.add(row, line, |children| {
                let name = Element::label(move || rows.get(&row).unwrap_or_default());
                children.add("name", name, |_| {});
            });
        }
    });
}

/// The bar of progress without a share, which moves at each frame.
fn progress(children: &mut Children<'_>) {
    let progress = Element::progress(None).style(|s| sized(s, 88.0, 4.0));
    children.add("progress", progress, |_| {});
}

/// Another window, that of `target`: its number, what the commands had it show more, and its button
/// *Close*.
pub fn other(children: &mut Children<'_>, target: TargetId, shown: Shown) {
    let panel = Element::container()
        .style(|s| {
            s.grow(1.0)
                .direction(FlexDirection::Column)
                .padding(20.0)
                .row_gap(16.0)
        })
        .class("panel");
    children.live("panel", panel, move |children| {
        let text = format!("Window {}", target.0);
        children.add("text", Element::label(text), |_| {});
        if shown.fields.get() {
            let field = Element::text_field("").style(|s| sized(s, 200.0, 28.0));
            children.add("name", field.named("other name"), |_| {});
        }
        if shown.spinning.get() {
            progress(children);
        }
        let close = Element::button("Close")
            .style(|s| sized(s, 88.0, 28.0))
            .on_press(move |_| shown.closing.update(|closing| closing.push(target)));
        children.add("close", close, |_| {});
    });
}

/// The dialog, in the middle of the window: nothing dims what lies below, which only a layer's backdrop does.
fn dialog(children: &mut Children<'_>, shown: Shown) {
    let middle = Element::container().style(|s| {
        s.grow(1.0)
            .justify(Justify::Center)
            .align_items(Align::Center)
    });
    children.add("middle", middle, |children| {
        let dialog = Element::container()
            .style(|s| {
                sized(s, 340.0, 140.0)
                    .direction(FlexDirection::Column)
                    .padding(20.0)
                    .row_gap(16.0)
            })
            .class("panel")
            .role(Role::Dialog)
            .named("about");
        children.add("dialog", dialog, |children| {
            let text = "An application on uwui alone, in a window of its own.";
            children.add("text", Element::label(text), |_| {});
            let row = Element::container().style(|s| s.justify(Justify::End));
            children.add("buttons", row, |children| {
                let close = Element::button("Close")
                    .style(|s| sized(s, 88.0, 28.0))
                    .on_press(move |ui| shown.close_dialog(ui));
                children.add("close", close, |_| {});
            });
        });
    });
}

fn sized(s: StyleBuilder, width: f32, height: f32) -> StyleBuilder {
    s.width(Dimension::Pixels(width))
        .height(Dimension::Pixels(height))
        .shrink(0.0)
}
