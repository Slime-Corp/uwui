//! What parts cost in a list: 100 000 rows that each hold a check box, drawn as its crate draws it, then by the
//! pieces of a look.

use uwui::behaviour::{Parts, Piece};
use uwui::host::TargetId;
use uwui::style::Align;
use uwui::text::literal;
use uwui::theme::{Look, StyleSheet};
use uwui::tree::{Element, Ui};
use uwui_components::{CHECK_BOX, check_box};

use crate::allocations::counted;
use crate::editor::{SCREEN, column, give_screen};
use crate::measure::{Context, Row, times};
use crate::text::{latin, latin_style};

const ROWS: usize = 100_000;
/// How many frames are timed: one in three shows another row.
const FRAMES: usize = 600;

/// A ring around the box, a shine on it, and a line under the whole: three pieces that the crate does not draw.
static PIECES: Parts = Parts::of(
    &CHECK_BOX,
    &[
        Piece::own("line").at([0.5, 1.0]),
        Piece::part("box")
            .under(&[Piece::own("ring")])
            .holds(&[Piece::own("shine").at([0.5, 0.0])]),
        Piece::part("tick"),
        Piece::part("label"),
    ],
);

/// Rules for the parts alone, which any look may give.
const PARTS_SHEET: &str = r##"
box { select kind=CheckBox part=box; paint background="#203040" border="#8090a0" border_width=1; }
box_checked { select kind=CheckBox part=box { states Checked; }; paint background="#4060c0"; }
label { select kind=CheckBox part=label; text color="#e0e0e0"; }
"##;

/// And for the pieces of this one.
const PIECES_SHEET: &str = r##"
line { select kind=CheckBox part=line; layout { size (%)100 1; }; paint background="#303030"; }
ring {
    select kind=CheckBox part=ring
    layout { margin start=-2 end=-2 top=-2 bottom=-2; }
    paint background="#182028"
}
shine { select kind=CheckBox part=shine; layout { size (%)80 2; }; paint background="#ffffff40"; }
"##;

pub fn list(context: &Context) -> Result<Vec<Row>, String> {
    let sheet = |text: &str| StyleSheet::from_text("parts.style", text);
    let looks = [
        (
            "as its crate draws it",
            Look::new().kinds(uwui_components::KINDS),
        ),
        (
            "its parts styled",
            Look::new()
                .kinds(uwui_components::KINDS)
                .sheet(sheet(PARTS_SHEET)),
        ),
        (
            "its parts styled and three pieces more",
            Look::new()
                .parts(&PIECES)
                .sheet(sheet(PARTS_SHEET))
                .sheet(StyleSheet::from_text("pieces.style", PIECES_SHEET)),
        ),
    ];
    let mut rows = Vec::new();
    for (what, look) in looks {
        rows.extend(scrolled(context, what, look)?);
    }
    Ok(rows)
}

/// A list whose rows hold a check box in `look`, scrolled by 7 pixels a frame.
fn scrolled(context: &Context, what: &str, look: Look) -> Result<Vec<Row>, String> {
    let mut ui = Ui::new(latin()?);
    ui.set_look(look).map_err(|error| error.to_string())?;
    give_screen(&mut ui);
    let root = ui.add_root("main", SCREEN, column);
    let fonts = latin_style().fonts;
    let mut list = None;
    let mut build = |ui: &mut Ui| {
        ui.build(root, 0, |children| {
            let element = Element::list(ROWS, 24.0).style(|s| s.grow(1.0));
            list = Some(children.add("list", element, |rows| {
                for row in rows.rows() {
                    let item = Element::container().style(|s| s.align_items(Align::Center));
                    rows.add(row, item, |children| {
                        let element = check_box(literal("Shown"), row % 2 == 0);
                        let element = element.style(|s| s.fonts(fonts.clone()));
                        children.add("shown", element, |_| {});
                    });
                }
            }));
        });
        list.expect("the build adds the list")
    };
    let list = build(&mut ui);
    let mut offset = 0.0;
    let mut scroll = |ui: &mut Ui| {
        offset += 7.0;
        ui.scroll_to(list, [0.0, offset]);
        build(ui);
        ui.frame(TargetId::MAIN)
    };
    // Until the texts kept from one frame to the next and the memory settle.
    for _ in 0..40 {
        scroll(&mut ui);
    }
    // The three frames of which one shows another row.
    let ((), taken) = counted(|| {
        for _ in 0..3 {
            scroll(&mut ui);
        }
    });
    let title = format!("a list of check boxes scrolled by 7 pixels a frame, {what}");
    let mut rows = vec![Row::count(
        format!("allocations of three frames, {title}"),
        taken.calls,
    )];
    let times = times(context.runs(FRAMES), || scroll(&mut ui));
    rows.extend(Row::times(&title, &times));
    Ok(rows)
}
