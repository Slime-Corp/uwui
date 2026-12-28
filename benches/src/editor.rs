//! The editor that `ui.tree.editor` and `ui.tree.look` build: a tree of an editor's size, of uwui's
//! elements alone.

use uwui::display::ImageKey;
use uwui::host::{TargetId, TargetSize};
use uwui::style::{Dimension, Display, FlexDirection, StyleBuilder, Track};
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme, Tokens};
use uwui::tree::{Element, ElementId, LayoutDirection, RootSettings, Ui};

/// Writes that an element lays its children out in a column.
pub fn column(s: StyleBuilder) -> StyleBuilder {
    s.direction(FlexDirection::Column)
}

/// Writes a size of `width` by `height` logical pixels.
fn sized(s: StyleBuilder, width: f32, height: f32) -> StyleBuilder {
    s.width(Dimension::Pixels(width))
        .height(Dimension::Pixels(height))
}

/// A root on the main target, from left to right.
pub const SCREEN: RootSettings = RootSettings {
    direction: LayoutDirection::LeftToRight,
    modal: false,
    target: TargetId::MAIN,
    person: false,
};

/// Gives `ui`'s main target 1920 × 1080 pixels at scale 1, as its host would.
pub fn give_screen(ui: &mut Ui) {
    let size = TargetSize::new([1920, 1080], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
}

/// An editor's window: a toolbar, a hierarchy, a viewport, an inspector and a browser of assets,
/// each panel a slot built by its own revision: for each of its labels, a row of the hierarchy
/// and of the browser, and a field of the inspector, a name and a value, in a component of ten.
pub struct Editor {
    pub ui: Ui,
    labels: Vec<String>,
    /// Writes the own style of its labels and buttons: the tree's text, or none under a look.
    text: fn(StyleBuilder) -> StyleBuilder,
    panels: [ElementId; 4],
    /// The value that the inspector shows in its first field, which a change moves.
    pub value: u64,
}

impl Editor {
    /// The tree, its interface declaring the lists of `tokens` first, styled by `sheets` and
    /// `themes`, its labels and buttons given `text` as their own style.
    pub fn new(
        fonts: Fonts,
        labels: Vec<String>,
        tokens: &[Tokens],
        sheets: &[StyleSheet],
        themes: &[Theme],
        text: fn(StyleBuilder) -> StyleBuilder,
    ) -> Self {
        let mut ui = Ui::new(fonts);
        for list in tokens {
            ui.declare_tokens(list).expect("names of the tree's own");
        }
        give_screen(&mut ui);
        let root = ui.add_root("main", SCREEN, column);
        ui.set_style(sheets, themes).expect("the tree's style");
        let mut panels = Vec::new();
        ui.build(root, 0, |children| {
            let toolbar = Element::container().style(|s| s.column_gap(4.0));
            panels.push(children.add_slot("toolbar", toolbar));
            let main =
                Element::container().style(|s| s.grow(1.0).min_height(Dimension::Pixels(0.0)));
            children.add("main", main, |children| {
                let panel = |width: f32| {
                    Element::scroll()
                        .style(|s| column(s).width(Dimension::Pixels(width)).padding(4.0))
                };
                panels.push(children.add_slot("hierarchy", panel(300.0)));
                let viewport = Element::container().style(|s| s.grow(1.0));
                children.add("viewport", viewport, |_| {});
                panels.push(children.add_slot("inspector", panel(400.0)));
                panels.push(children.add_slot("assets", panel(300.0)));
            });
        });
        let mut editor = Self {
            ui,
            labels,
            text,
            panels: [panels[0], panels[1], panels[2], panels[3]],
            value: 0,
        };
        editor.build(0);
        editor
    }

    /// Builds the panels whose revision moved: all of them at first, then the inspector alone,
    /// which reads `revision`.
    pub fn build(&mut self, revision: u64) {
        let [toolbar, hierarchy, inspector, assets] = self.panels;
        let labels = &self.labels;
        let text = self.text;
        let button = |label: String| Element::button(label).style(text);
        self.ui.build(toolbar, 0, |children| {
            for index in 0..30_usize {
                children.add(index, button(format!("Tool {index}")), |_| {});
            }
        });
        self.ui.build(hierarchy, 0, |children| {
            for (index, label) in labels.iter().enumerate() {
                let row = Element::container()
                    .style(|s| s.padding_start((index % 4) as f32 * 12.0).column_gap(4.0));
                children.add(index, row, |children| {
                    children.add("name", Element::label(label.as_str()).style(text), |_| {});
                    children.add("shown", button("o".to_owned()), |_| {});
                });
            }
        });
        let value = self.value;
        // A component's fields in a grid of names and values, ten to a component.
        self.ui.build(inspector, revision, |children| {
            let grid = |s: StyleBuilder| {
                s.display(Display::Grid)
                    .columns(vec![Track::Pixels(160.0), Track::Fraction(1.0)])
                    .row_gap(2.0)
                    .column_gap(8.0)
            };
            for (component, fields) in labels.chunks(10).enumerate() {
                children.add(component, Element::container().style(column), |children| {
                    let header = Element::label(fields[0].as_str()).style(text);
                    children.add("header", header, |_| {});
                    children.add(
                        "fields",
                        Element::container().style(grid).class("fields"),
                        |children| {
                            for (index, label) in fields.iter().enumerate() {
                                let name = Element::label(label.as_str()).style(text);
                                children.add(format!("{index} name"), name, |_| {});
                                let first = component == 0 && index == 0;
                                let shown = if first { value } else { index as u64 };
                                let value = Element::label(format!("{shown}.25")).style(text);
                                children.add(format!("{index} value"), value, |_| {});
                            }
                        },
                    );
                });
            }
        });
        self.ui.build(assets, 0, |children| {
            for (index, label) in labels.iter().enumerate() {
                let row = Element::container().style(|s| s.column_gap(4.0));
                children.add(index, row, |children| {
                    let icon =
                        Element::image(ImageKey(index as u64 % 16)).style(|s| sized(s, 16.0, 16.0));
                    children.add("icon", icon, |_| {});
                    children.add("name", Element::label(label.as_str()).style(text), |_| {});
                });
            }
        });
    }
}
