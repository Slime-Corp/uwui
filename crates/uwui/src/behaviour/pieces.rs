//! What a look draws a kind of widget with, in place of what its own crate does: its parts, those left out not
//! drawn, and pieces of the look's own around them.

use super::context::{Boxed as _, Drawn, World as _};
use super::{DrawCx, KindSpec, is_states_name, same};
use crate::Rect;
use crate::style::{Dimension, LayoutStyle, PaintStyle};

/// The pieces that draw the widgets of a kind, given by a [look](crate::theme::Look) from whatever crate, over
/// the box of the widget and in their order. They take the place of all that the widget would draw of its parts,
/// so that one left out is not drawn; what a widget draws in no part stays under them. No code of the look's
/// runs as a widget draws or changes: these are data, and the rules of the style sheets reach them by their
/// names, `select kind=mixer.fader part=halo`, in the states of the widget.
///
/// ```
/// use uwui::behaviour::{KindSpec, PartSpec, Parts, Piece};
///
/// // Of the crate of widgets.
/// static FADER: KindSpec =
///     KindSpec::new("mixer.fader").parts(&[PartSpec::new("rail"), PartSpec::new("knob")]);
///
/// // Of the look, in another: a halo under the knob, and a notch in the middle of it.
/// static PARTS: Parts = Parts::of(
///     &FADER,
///     &[
///         Piece::part("rail"),
///         Piece::part("knob")
///             .under(&[Piece::own("halo")])
///             .holds(&[Piece::own("notch")]),
///     ],
/// );
/// # assert_eq!(PARTS.kind().name(), "mixer.fader");
/// ```
#[derive(Debug)]
pub struct Parts {
    pub(crate) kind: &'static KindSpec,
    pieces: &'static [Piece],
}

/// A piece of what draws a widget ([`Parts`]).
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    name: &'static str,
    what: What,
    at: [f32; 2],
    under: &'static [Self],
    holds: &'static [Self],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// A part of the kind, whose box and content its widget gives.
    Part,
    /// A slot of the kind, whose box is that of what the program put there.
    Slot,
    /// One that the look adds.
    Own,
}

impl Piece {
    const fn new(name: &'static str, what: What) -> Self {
        Self {
            name,
            what,
            at: [0.5; 2],
            under: &[],
            holds: &[],
        }
    }

    /// The part `name` of the kind, in the box that its widget gives it, with what its widget draws in it; as
    /// many times as its widget draws it.
    pub const fn part(name: &'static str) -> Self {
        Self::new(name, What::Part)
    }

    /// What the program put in the slot `name` of the kind, which is drawn over every piece: this one has its
    /// box and draws nothing, for what lies [under](Self::under) it; nothing where the program put nothing.
    pub const fn slot(name: &'static str) -> Self {
        Self::new(name, What::Slot)
    }

    /// A box of the look's own, `name` in its rules, which alone say how it is painted and how large it is.
    /// It lies in the box of the piece that holds it, or of the widget: it fills it but for its margins,
    /// `layout { margin { … } }`, which a negative length widens; or it takes the width and the height of its
    /// `layout { size … }`, a share, `(%)50`, being of that box. Its size changes nothing of the widget's.
    pub const fn own(name: &'static str) -> Self {
        Self::new(name, What::Own)
    }

    /// Where a piece of the look's own lies in the room left by its size and its margins: a share of it before
    /// the piece, along the line, from its start, then down; the middle, `[0.5, 0.5]`, unless said.
    ///
    /// # Panics
    ///
    /// Which stops the build of one written in a `static` or a `const`: for a share out of 0 to 1, or a piece
    /// that is not the look's own, whose place its widget gives.
    #[must_use]
    pub const fn at(mut self, share: [f32; 2]) -> Self {
        assert!(
            matches!(self.what, What::Own),
            "a widget places its own parts and slots"
        );
        assert!(
            share[0] >= 0.0 && share[0] <= 1.0 && share[1] >= 0.0 && share[1] <= 1.0,
            "a piece lies at a share of the room left, from 0 to 1"
        );
        self.at = share;
        self
    }

    /// The pieces of the look's own that lie under it, in its box or past it.
    #[must_use]
    pub const fn under(mut self, pieces: &'static [Self]) -> Self {
        self.under = pieces;
        self
    }

    /// The pieces of the look's own that lie on its box, under what its widget draws in it.
    #[must_use]
    pub const fn holds(mut self, pieces: &'static [Self]) -> Self {
        self.holds = pieces;
        self
    }
}

impl Parts {
    /// What draws the widgets of `kind`: `pieces`, the first under the others.
    ///
    /// # Panics
    ///
    /// Which stops the build of one written in a `static` or a `const`: if a piece names a part or a slot that
    /// `kind` has not, or lies under or on another without being the look's own; if two pieces have one name,
    /// or one of the look's own that of a part or a slot of `kind`, or a name that is not a lowercase letter,
    /// then lowercase letters, digits or `_`.
    pub const fn of(kind: &'static KindSpec, pieces: &'static [Piece]) -> Self {
        check(kind, pieces, pieces, true);
        Self { kind, pieces }
    }

    /// The kind that it draws.
    pub const fn kind(&self) -> &'static KindSpec {
        self.kind
    }

    /// The names of the look's own pieces.
    pub(crate) fn own_names(&self) -> impl Iterator<Item = &'static str> {
        let mut waiting: Vec<&Piece> = self.pieces.iter().collect();
        std::iter::from_fn(move || {
            loop {
                let piece = waiting.pop()?;
                waiting.extend(piece.under.iter().chain(piece.holds));
                if piece.what == What::Own {
                    return Some(piece.name);
                }
            }
        })
    }
}

/// Whether a rule for a piece of a look's own may set the leaf at `path`.
pub(crate) fn own_piece_takes(path: &str) -> bool {
    let of = |group: &str| path.starts_with(group);
    (of("paint.") && path != "paint.backdrop")
        || of("transition.")
        || of("layout.size")
        || of("layout.margin")
}

/// How many times `pieces`, and those that they hold, name `name`.
const fn times(pieces: &[Piece], name: &str) -> usize {
    let (mut at, mut found) = (0, 0);
    while at < pieces.len() {
        let piece = &pieces[at];
        if same(piece.name, name) {
            found += 1;
        }
        found += times(piece.under, name) + times(piece.holds, name);
        at += 1;
    }
    found
}

/// Checks `pieces`, those of a tree or those that one of its pieces holds, `all` being the tree's.
const fn check(kind: &KindSpec, all: &[Piece], pieces: &[Piece], top: bool) {
    let mut at = 0;
    while at < pieces.len() {
        let piece = &pieces[at];
        let (part, slot) = (kind.has_part(piece.name), kind.has_slot(piece.name));
        match piece.what {
            What::Part => assert!(part, "the kind has no part of this name"),
            What::Slot => assert!(slot, "the kind has no slot of this name"),
            What::Own => {
                assert!(
                    !part && !slot,
                    "a piece of the look's own has the name of a part or a slot of the kind"
                );
                assert!(
                    is_states_name(piece.name),
                    "a piece is named in lowercase letters, digits and `_`, a letter first"
                );
            }
        }
        assert!(
            top || matches!(piece.what, What::Own),
            "a widget places its own parts and slots: only a piece of the look's own lies in another"
        );
        assert!(times(all, piece.name) == 1, "two pieces have one name");
        check(kind, all, piece.under, false);
        check(kind, all, piece.holds, false);
        at += 1;
    }
}

/// What a widget drew of one of its parts, kept until the look's pieces are laid.
#[derive(Debug, Default)]
pub(crate) struct Group {
    pub(super) name: &'static str,
    pub(super) rect: Rect,
    /// What the widget cuts it to, and so what lies around it.
    pub(super) clip: Option<Rect>,
    pub(super) opacity: f32,
    pub(super) boxes: Drawn,
    pub(super) content: Drawn,
}

/// Where pieces are laid: in what box, cut to what, seen through what.
#[derive(Clone, Copy)]
struct Room {
    rect: Rect,
    clip: Option<Rect>,
    opacity: f32,
}

impl DrawCx<'_> {
    /// Lays the pieces that the look draws the widget with, once it has drawn its parts, where it gives some.
    pub(crate) fn lay_pieces(&mut self) {
        // Another look may give some to a widget that names no part as it draws.
        let styles = self.0.held.reads.facts.parts.clone();
        self.0.held.reads.mask |= super::reads::bit::PARTS;
        let Some(tree) = styles.and_then(|styles| styles.tree) else {
            return;
        };
        let mut groups = std::mem::take(&mut self.0.held.groups);
        for piece in tree.pieces {
            match piece.what {
                What::Part => {
                    for group in groups.iter_mut().filter(|group| group.name == piece.name) {
                        let room = Room {
                            rect: group.rect,
                            clip: group.clip,
                            opacity: group.opacity,
                        };
                        self.lay(piece.under, room);
                        self.0.held.drawn.append(&mut group.boxes);
                        self.lay(piece.holds, room);
                        self.0.held.drawn.append(&mut group.content);
                    }
                }
                What::Slot => {
                    if let Some(rect) = self.slot(piece.name) {
                        let room = Room {
                            rect,
                            clip: None,
                            opacity: 1.0,
                        };
                        self.lay(piece.under, room);
                        self.lay(piece.holds, room);
                    }
                }
                What::Own => {
                    let [width, height] = self.size();
                    let room = Room {
                        rect: Rect::new(0.0, 0.0, width, height),
                        clip: None,
                        opacity: 1.0,
                    };
                    self.lay(std::slice::from_ref(piece), room);
                }
            }
        }
    }

    /// Lays `pieces`, a look's own, in `room`.
    fn lay(&mut self, pieces: &'static [Piece], room: Room) {
        let clip = std::mem::replace(&mut self.0.held.clip, room.clip);
        for piece in pieces {
            // Without a rule for it, it paints nothing and fills its room.
            let style = self.part_style(piece.name, &PaintStyle::default());
            let (paint, rect) = match &style {
                Some(style) => (style.paint, self.piece_box(piece, &style.layout, room.rect)),
                None => (PaintStyle::default(), room.rect),
            };
            let inside = Room {
                rect,
                opacity: room.opacity * paint.opacity.clamp(0.0, 1.0),
                ..room
            };
            self.lay(piece.under, inside);
            self.push_box(&paint, rect, inside.opacity);
            self.lay(piece.holds, inside);
        }
        self.0.held.clip = clip;
    }

    /// The box of `piece`, sized by `layout`, in `outer`.
    fn piece_box(&mut self, piece: &Piece, layout: &LayoutStyle, outer: Rect) -> Rect {
        let (scale, margin) = (self.scale(), layout.margin);
        let left = [margin.start * scale, margin.top * scale];
        let outer_size = [outer.width, outer.height];
        let room = [
            outer.width - left[0] - margin.end * scale,
            outer.height - left[1] - margin.bottom * scale,
        ];
        let size: [f32; 2] = std::array::from_fn(|axis| {
            let size = match layout.size[axis] {
                Dimension::Pixels(length) => length * scale,
                Dimension::Share(share) => outer_size[axis] * share,
                Dimension::Auto => room[axis],
            };
            size.max(0.0)
        });
        let [mut x, y]: [f32; 2] =
            std::array::from_fn(|axis| left[axis] + (room[axis] - size[axis]) * piece.at[axis]);
        if self.right_to_left() {
            x = outer.width - x - size[0];
        }
        Rect::new(outer.x + x, outer.y + y, size[0], size[1])
    }
}
