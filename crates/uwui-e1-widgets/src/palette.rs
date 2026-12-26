//! A palette of commands: a widget composed of elements, with signals of its own, that knows no
//! more of uwui than any program does.

use slime_input::NamedKey;
use uwui::action::{Action, ActionKind, FieldValue};
use uwui::declaration::Call;
use uwui::signals::{self, Signal};
use uwui::style::{Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, Opens, Role};

use crate::field::Field;

/// What a palette offers: each command by the name that finds it, and what it runs.
pub type Commands = Vec<(String, Call)>;

const KEYS: &[NamedKey] = &[NamedKey::ArrowDown, NamedKey::ArrowUp, NamedKey::Enter];

/// Has `owner`, a slot of the program's, open a palette of `commands` when pressed; the signal
/// that opens it otherwise. The command chosen reaches the program as an
/// [`ActionKind::Run`]. The palette is its scope's: it goes with it.
pub fn palette(owner: ElementId, commands: Signal<Commands>) -> Signal<bool> {
    let open = signals::signal(false);
    let query = signals::signal(String::new());
    // How far the arrows went from the first command found.
    let moved = signals::signal(0_isize);
    let show = move |shown: bool| {
        query.set(String::new());
        moved.set(0);
        open.set(shown);
    };
    signals::on_action(owner, move |_, action| match action.kind {
        ActionKind::Press => show(!open.get()),
        ActionKind::LayerLeft { .. } => show(false),
        _ => {}
    });
    let found = signals::memo(move || {
        let query = query.with(|query| query.to_lowercase());
        commands.with(|commands| {
            let each = commands.iter();
            let each = each.filter(|(name, _)| name.to_lowercase().contains(&query));
            each.cloned().collect::<Commands>()
        })
    });
    let chosen = move || {
        let count = found.with(Vec::len) as isize;
        (count > 0).then(|| moved.get().rem_euclid(count) as usize)
    };
    let mut revision = 0;
    signals::effect(move |ui| {
        revision += 1;
        let (mut around, mut field, mut rows) = (None, None, Vec::new());
        ui.build(owner, revision, |children| {
            if !open.get() {
                return;
            }
            children.layer("palette", Opens::top(64.0).focus(), |layer| {
                let column = Element::container()
                    .style(|s| {
                        s.direction(FlexDirection::Column)
                            .width(Dimension::Pixels(320.0))
                    })
                    .keys(KEYS);
                around = Some(layer.add("around", column, |children| {
                    let search = Element::from(Field::search("")).named("Command");
                    field = Some(children.add("search", search, |_| {}));
                    let list = Element::scroll()
                        .style(|s| {
                            s.direction(FlexDirection::Column)
                                .max_height(Dimension::Pixels(120.0))
                        })
                        .role(Role::ListBox);
                    children.add("commands", list, |children| {
                        for (name, call) in found.get() {
                            let row = Element::button(name.as_str())
                                .role(Role::ListBoxOption)
                                .runs(call)
                                .style(|s| s.height(Dimension::Pixels(30.0)).shrink(0.0));
                            rows.push(children.add(name, row, |_| {}));
                        }
                    });
                }));
            });
        });
        let (Some(around), Some(field)) = (around, field) else {
            return;
        };
        ui.set_active(field, chosen().map(|at| rows[at]));
        signals::on_action(field, move |_, action| {
            if let ActionKind::Changed(FieldValue::Text(text)) = &action.kind {
                query.set(text.clone());
                moved.set(0);
            }
        });
        signals::on_action(around, move |ui, action| match action.kind {
            ActionKind::Key(NamedKey::ArrowDown) => moved.update(|moved| *moved += 1),
            ActionKind::Key(NamedKey::ArrowUp) => moved.update(|moved| *moved -= 1),
            ActionKind::Key(NamedKey::Enter) => {
                if let Some(at) = chosen() {
                    let call = found.with(|found| found[at].1.clone());
                    show(false);
                    ui.act(Action {
                        element: None,
                        kind: ActionKind::Run(call),
                        origin: signals::cause(),
                    });
                }
            }
            _ => {}
        });
        for row in rows {
            // Its press runs its command, which is the program's to read: passed on.
            signals::on_action(row, move |ui, action| {
                if let ActionKind::Run(_) = &action.kind {
                    show(false);
                    ui.act(Action {
                        element: None,
                        ..action.clone()
                    });
                }
            });
        }
    });
    open
}
