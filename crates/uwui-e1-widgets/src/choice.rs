//! A list to choose from, uwui's own written again out of it: a widget shows the choice, and what
//! it opens is composed of uwui's own elements in a layer.

use std::rc::Rc;
use std::sync::Arc;

use slime_input::{Key, NamedKey};
use uwui::Rect;
use uwui::action::{Action, ActionKind, FieldValue};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    LayOut, Lent, MeaningCx, MeasureCx, Measured, MountCx, Refused, Room, World,
};
use uwui::signals::{self, Signal};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::{TextBounds, TextLayout};
use uwui::tree::{
    Along, Children, ChoiceOption, Element, ElementId, ItemMark, Opens, Role, Side, Ui,
};

use crate::check::beside;

/// The options offered.
pub type Options = Rc<[ChoiceOption]>;

/// What the widget and its list share.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shared {
    options: Signal<Options>,
    chosen: Signal<usize>,
    /// Open, its list has the focus if a key opened it, once for each number.
    open: Signal<Option<(bool, u32)>>,
}

/// Adds to `children`, under `key`, a list to choose from among `options`, `chosen` the place that
/// the program gives: the person's stays until the program gives another. `dress` styles it.
pub fn choice(
    children: &mut Children<'_>,
    key: &str,
    options: Options,
    chosen: usize,
    dress: impl FnOnce(Element) -> Element,
) -> ElementId {
    let shared = children.once_for(key, || Shared {
        options: signals::signal(Rc::clone(&options)),
        chosen: signals::signal(chosen),
        open: signals::signal(None),
    });
    if shared.options.with(|held| *held != options) {
        shared.options.set(Rc::clone(&options));
    }
    let shown = Choice {
        options,
        given: chosen,
        shared,
    };
    let slot = children.add_slot(key, dress(Element::behaviour(shown)));
    children.once(slot, |_, slot| lists(slot, shared));
    slot
}

/// The list of `slot`, built while it is open.
fn lists(slot: ElementId, shared: Shared) {
    signals::on_action(slot, move |_, action| {
        if let ActionKind::LayerLeft { .. } = action.kind {
            shared.open.set(None);
        }
    });
    let mut revision = 0;
    signals::effect(move |ui| {
        revision += 1;
        let open = shared.open.get();
        let mut items = Vec::new();
        let options = shared.options.get();
        let chosen = shared.chosen.get();
        let width = wide(ui, slot);
        ui.build(slot, revision, |children| {
            if open.is_none() {
                return;
            }
            children.layer(
                "choices",
                Opens::beside(Side::Below, Along::Start),
                |layer| {
                    let menu = Element::menu()
                        .style(|s| {
                            s.direction(FlexDirection::Column)
                                .min_width(Dimension::Pixels(width))
                        })
                        .role(Role::ListBox);
                    layer.add("options", menu, |menu| {
                        for (place, option) in options.iter().enumerate() {
                            let mark = ItemMark::Check(place == chosen);
                            let item = Element::menu_item(option.label.as_str(), "", mark)
                                .role(Role::ListBoxOption);
                            let item = match &option.help {
                                Some(help) => item.help(help.title.as_str(), help.text.as_str()),
                                None => item,
                            };
                            items.push(menu.add(place, item, |_| {}));
                        }
                    });
                },
            );
        });
        for (place, &item) in items.iter().enumerate() {
            let mut state = ui.state(item).expect("built");
            state.selected = place == chosen;
            state.disabled = options[place].disabled;
            ui.set_state(item, state);
            signals::on_press(item, move |ui| {
                if shared.options.with(|options| free(options, place)) {
                    choose(ui, slot, shared, place);
                }
                shared.open.set(None);
            });
        }
        if let Some((true, _)) = open
            && let Some(place) = nearest(&options, chosen)
        {
            ui.set_focus(Some(items[place]));
        }
    });
}

/// How wide `slot` is, in logical pixels.
fn wide(ui: &Ui, slot: ElementId) -> f32 {
    let target = ui.root_settings(slot).map(|settings| settings.target);
    let size = target.and_then(|target| ui.target_size(target));
    let width = ui.rect(slot).map_or(0.0, |rect| rect.width);
    width / size.map_or(1.0, |size| size.scale())
}

/// The item at `place` was pressed: the program reads it as `slot`'s.
fn choose(ui: &mut Ui, slot: ElementId, shared: Shared, place: usize) {
    if shared.chosen.get() == place {
        return;
    }
    shared.chosen.set(place);
    for kind in [ActionKind::Changed, ActionKind::Committed] {
        ui.act(Action {
            element: Some(slot),
            kind: kind(FieldValue::Chosen(place)),
            origin: signals::cause(),
        });
    }
}

/// What shows the choice.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    options: Options,
    given: usize,
    shared: Shared,
}

static KIND: KindSpec = KindSpec::new("e1.choice")
    .press()
    .acts(&[ActSpec::for_agents("set_value")]);

impl Choice {
    fn layout(&self, label: &str, cx: &mut impl LayOut) -> Arc<TextLayout> {
        let style = cx.text_style().clone();
        cx.lay_out(label, &style, TextBounds::default())
    }

    /// Chooses `place`, one of its options; gives what the program is told, if it changed.
    fn choose(&self, place: usize) -> Option<FieldValue> {
        let changed = self.shared.chosen.get() != place;
        changed.then(|| {
            self.shared.chosen.set(place);
            FieldValue::Chosen(place)
        })
    }

    fn open(&self, by_keys: bool) {
        self.shared.open.update(|open| {
            *open = Some((by_keys, open.map_or(0, |(_, times)| times + 1)));
        });
    }
}

impl Behaviour for Choice {
    /// What the program gave last.
    type State = usize;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> usize {
        self.given
    }

    fn given(&self, state: &mut Lent<'_, usize>, _: &mut GivenCx<'_>) {
        let last = self.options.len().saturating_sub(1);
        // The person's choice stays among the options, which may be fewer now.
        let chosen = self.shared.chosen.get();
        let now = if **state == self.given {
            chosen
        } else {
            self.given
        };
        **state = self.given;
        if now.min(last) != chosen {
            self.shared.chosen.set(now.min(last));
        }
    }

    fn measure(&self, _: &usize, _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let size = cx.control().size * cx.scale();
        let mut least = [0.0_f32, size];
        for option in &*self.options {
            let layout = self.layout(&option.label, cx);
            least[0] = least[0].max(layout.width().ceil());
            least[1] = least[1].max(layout.height().ceil());
        }
        Measured {
            size: [least[0] + size * 1.5, least[1]],
            baseline: None,
        }
    }

    fn draw(&self, _: &usize, cx: &mut DrawCx<'_>) {
        let content = cx.content();
        cx.clipped(content, |cx| {
            let chosen = cx.read(self.shared.chosen);
            let (control, scale) = (cx.control(), cx.scale());
            let (rtl, down) = (cx.right_to_left(), cx.icons().down.clone());
            let size = control.size * scale;
            let gap = size / 2.0;
            let middle = content.y + content.height / 2.0;
            let end = if rtl {
                content.x
            } else {
                content.x + content.width - size
            };
            let place = Rect::new(end, middle - size / 2.0, size, size);
            if !cx.icon(&down, place, size, control.mark) {
                let (long, thin) = (size * 0.5, (size * 0.15).max(scale));
                let bar = Rect::new(end + (size - long) / 2.0, middle - thin / 2.0, long, thin);
                cx.fill(bar, 0.0, control.mark);
            }
            let width = (content.width - size - gap).max(0.0);
            let label = self.options.get(chosen).map_or("", |option| &option.label);
            let layout = self.layout(label, cx);
            let area = if rtl {
                content.x + size + gap
            } else {
                content.x
            };
            let origin = [
                beside(rtl, &layout, area, width),
                middle - layout.height() / 2.0,
            ];
            let color = cx.text_look().color;
            cx.text(origin, layout, color);
        });
    }

    fn meaning(&self, _: &usize, cx: &mut MeaningCx<'_>) {
        cx.role(Role::ComboBox);
        cx.opens_popup();
        let chosen = cx.read(self.shared.chosen);
        if let Some(option) = self.options.get(chosen) {
            cx.value(option.label.as_str());
        }
    }

    fn input(&self, _: &mut Lent<'_, usize>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        let Event::Key(key) = event else {
            return Handled::No;
        };
        let Key::Named(named) = key.logical else {
            return Handled::No;
        };
        // Open, the arrows go into its list.
        if self.shared.open.get().is_some() {
            let arrow = matches!(named, NamedKey::ArrowDown | NamedKey::ArrowUp);
            if arrow {
                self.open(true);
            }
            return if arrow { Handled::Yes } else { Handled::No };
        }
        let (options, chosen) = (&self.options, self.shared.chosen.get());
        let last = options.len().saturating_sub(1);
        let place = match named {
            NamedKey::ArrowDown if cx.modifiers().alt => {
                self.open(true);
                return Handled::Yes;
            }
            NamedKey::F4 => {
                self.open(true);
                return Handled::Yes;
            }
            NamedKey::ArrowDown => enabled(options, chosen, 1, 1),
            NamedKey::ArrowUp => enabled(options, chosen, 1, -1),
            NamedKey::Home => enabled(options, 0, 0, 1),
            NamedKey::End => enabled(options, last, 0, -1),
            _ => return Handled::No,
        };
        if let Some(value) = place.and_then(|place| self.choose(place)) {
            cx.changed(value.clone());
            cx.committed(value);
        }
        Handled::Yes
    }

    fn act(
        &self,
        _: &mut Lent<'_, usize>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        match act {
            Act::Press { pointer } => {
                if self.shared.open.get().is_some() {
                    self.shared.open.set(None);
                } else {
                    self.open(!pointer);
                }
                Ok(())
            }
            // One of its options, or the place of one.
            Act::SetValue(text) => {
                let mut options = self.options.iter();
                let named = options.position(|option| option.label == *text);
                let place = named.or_else(|| text.trim().parse().ok());
                let place = place.filter(|&place| free(&self.options, place));
                if let Some(value) = self.choose(place.ok_or(Refused::Value)?) {
                    cx.changed(value.clone());
                    cx.committed(value);
                }
                Ok(())
            }
            _ => Err(Refused::Unknown),
        }
    }
}

fn free(options: &[ChoiceOption], place: usize) -> bool {
    options.get(place).is_some_and(|option| !option.disabled)
}

/// The first option that is not disabled, from `from` and `skip` places past it, towards `towards`,
/// 1 or -1; none where there is none that way.
fn enabled(options: &[ChoiceOption], from: usize, skip: usize, towards: isize) -> Option<usize> {
    let mut place = from.checked_add_signed(towards * skip as isize)?;
    while place < options.len() {
        if free(options, place) {
            return Some(place);
        }
        place = place.checked_add_signed(towards)?;
    }
    None
}

/// The option nearest to `place` that is not disabled, itself or after it first.
fn nearest(options: &[ChoiceOption], place: usize) -> Option<usize> {
    enabled(options, place, 0, 1).or_else(|| enabled(options, place, 0, -1))
}
