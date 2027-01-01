//! The contract that a widget is written on (`docs/rules/widgets.md`), tried by widgets that this test
//! writes as any crate would: which of their calls are made again, by what each read; the input that they
//! are given; what they tell the program, and because of whom.

use std::cell::RefCell;
use std::rc::Rc;

use uwui::action::{ActionKind, FieldValue, Origin};
use uwui::host::{TargetId, TargetSize};
use uwui::text::Fonts;
use uwui::tree::{Children, Element, ElementId, FrameStats, RootSettings, Ui};

mod causes;
mod fails;
mod given;
mod input;
mod kinds;
mod locale;
mod parts;
mod pieces;
mod random;
mod reads;
mod states;

const MAIN: TargetId = TargetId::MAIN;
const AGENT: Origin = Origin::Agent(7);

/// What the calls of a widget wrote down as they were made.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn note(&self, what: impl Into<String>) {
        self.0.borrow_mut().push(what.into());
    }

    /// What was written since last taken.
    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

/// Two descriptions of a widget differ by what they describe, never by where they write it down.
impl PartialEq for Log {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Log {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Log")
    }
}

/// An interface of 400 by 300 logical pixels whose one root shows a view.
struct App {
    ui: Ui,
    root: ElementId,
    built: u64,
}

impl App {
    fn empty() -> Self {
        let path = format!("{}/tests/fonts/NotoSans.ttf", env!("CARGO_MANIFEST_DIR"));
        let mut fonts = Fonts::new();
        fonts
            .register(std::fs::read(path).expect("the tests' font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        ui.check_behaviours(true);
        let size = TargetSize::new([400, 300], 1.0).expect("a size");
        ui.set_target_size(MAIN, size);
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let built = 0;
        Self { ui, root, built }
    }

    /// One whose view runs once.
    fn viewed(view: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut app = Self::empty();
        app.ui.view(app.root, view);
        app.frame();
        app
    }

    /// One whose root holds `widget`, which [`App::give`] gives again.
    fn of(widget: Element) -> Self {
        let mut app = Self::empty();
        app.give(widget);
        app.frame();
        app
    }

    /// The program gives its widget again.
    fn give(&mut self, widget: Element) {
        self.built += 1;
        let (root, built) = (self.root, self.built);
        self.ui.as_origin(Origin::Program, |ui| {
            ui.build(root, built, |children| {
                children.add("widget", widget, |_| {});
            });
        });
    }

    fn frame(&mut self) -> FrameStats {
        self.ui.frame(MAIN).1
    }

    fn id(&self, path: &str) -> ElementId {
        let path = format!("main/{path}");
        self.ui.element_by_path(&path).expect("an element there")
    }

    fn widget(&self) -> ElementId {
        self.id("widget")
    }

    /// The values that the program was told, and because of whom.
    fn told(&mut self) -> Vec<String> {
        let actions = self.ui.take_actions().into_iter();
        let told = actions.map(|action| {
            let what = match action.kind {
                ActionKind::Changed(FieldValue::Number(value)) => format!("changed {value}"),
                ActionKind::Committed(FieldValue::Number(value)) => format!("committed {value}"),
                kind => format!("{kind:?}"),
            };
            format!("{what} by {:?}", action.origin)
        });
        told.collect()
    }

    fn problems(&self) -> Vec<String> {
        self.ui.problems().map(ToString::to_string).collect()
    }
}
