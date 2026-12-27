//! A group of elements placed as one: turned, slanted, scaled, shifted, and cut by a shape, after its
//! layout, which knows nothing of it.

use crate::Rect;

/// How a group is placed about the middle of its box, once laid out: scaled, slanted, turned, then
/// shifted. What it holds is laid out as if it stood straight, and each widget of its reads the
/// pointer in its own box; what reads boxes from outside, [`Ui::rect`](crate::tree::Ui::rect),
/// layers, screen readers and agents, gets the straight box around what shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    /// How far it turns, in degrees, clockwise.
    pub turn: f32,
    /// How far each axis leans, in degrees, across then down.
    pub slant: [f32; 2],
    /// How much larger it shows, across then down.
    pub scale: [f32; 2],
    /// Where it moves, in logical pixels.
    pub shift: [f32; 2],
    /// The shape that cuts it: its box with corners of these radii, in logical pixels, top left,
    /// top right, bottom right, bottom left. Outside it nothing is drawn nor pressed. None cuts
    /// nothing.
    pub shape: Option<[f32; 4]>,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            turn: 0.0,
            slant: [0.0; 2],
            scale: [1.0; 2],
            shift: [0.0; 2],
            shape: None,
        }
    }
}

impl Group {
    /// How it places what lies in `rect`, its box, `scale` pixels per logical one.
    pub(crate) fn on(&self, rect: Rect, scale: f32) -> Affine {
        let [across, down] = self.slant.map(|lean| lean.to_radians().tan());
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let [sx, sy] = self.scale;
        // Scaled, slanted, then turned.
        let [a, b, c, d] = [sx, across * sy, down * sx, sy];
        let by = [
            cos * a - sin * c,
            cos * b - sin * d,
            sin * a + cos * c,
            sin * b + cos * d,
        ];
        let middle = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
        let linear = Affine { by, to: [0.0; 2] };
        let moved = linear.apply(middle);
        let to = [0, 1].map(|axis| middle[axis] - moved[axis] + self.shift[axis] * scale);
        Affine { by, to }
    }
}

/// A placement of the plane: `[x y]` goes to `[by0 x + by1 y + to0, by2 x + by3 y + to1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// The turn, the slant and the scale, a row after another.
    pub by: [f32; 4],
    /// The shift.
    pub to: [f32; 2],
}

impl Affine {
    /// What moves nothing.
    pub const IDENTITY: Self = Self {
        by: [1.0, 0.0, 0.0, 1.0],
        to: [0.0; 2],
    };

    /// Where it puts `point`.
    pub fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d] = self.by;
        [a * x + b * y + self.to[0], c * x + d * y + self.to[1]]
    }

    /// This one after `first`.
    pub(crate) fn after(&self, first: &Self) -> Self {
        let ([a, b, c, d], [e, f, g, h]) = (self.by, first.by);
        Self {
            by: [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h],
            to: self.apply(first.to),
        }
    }

    /// What undoes it; none where it flattens the plane.
    pub(crate) fn inverse(&self) -> Option<Self> {
        let [a, b, c, d] = self.by;
        let flat = a * d - b * c;
        if !flat.is_finite() || flat.abs() < 1e-6 {
            return None;
        }
        let by = [d / flat, -b / flat, -c / flat, a / flat];
        let moved = Self { by, to: [0.0; 2] }.apply(self.to);
        Some(Self {
            by,
            to: moved.map(|to| -to),
        })
    }

    /// The straight box around where it puts `rect`.
    pub(crate) fn around(&self, rect: Rect) -> Rect {
        let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
        let corners = [
            [rect.x, rect.y],
            [right, rect.y],
            [rect.x, bottom],
            [right, bottom],
        ]
        .map(|at| self.apply(at));
        let edge = |axis: usize, pick: fn(f32, f32) -> f32| {
            corners
                .iter()
                .map(|at| at[axis])
                .reduce(pick)
                .unwrap_or_default()
        };
        let (x, y) = (edge(0, f32::min), edge(1, f32::min));
        Rect::new(x, y, edge(0, f32::max) - x, edge(1, f32::max) - y)
    }
}

/// Whether `rect` with corners of `radii` holds the point.
pub(crate) fn shape_holds(rect: Rect, radii: [f32; 4], [x, y]: [f32; 2]) -> bool {
    if !crate::tree::inside(rect, x, y) {
        return false;
    }
    let (left, top) = (
        x < rect.x + rect.width / 2.0,
        y < rect.y + rect.height / 2.0,
    );
    let corner = match (left, top) {
        (true, true) => 0,
        (false, true) => 1,
        (false, false) => 2,
        (true, false) => 3,
    };
    let radius = radii[corner].min(rect.width.min(rect.height) / 2.0);
    let past = |at: f32, start: f32, length: f32, first: bool| {
        let from = if first {
            at - start
        } else {
            start + length - at
        };
        (radius - from).max(0.0)
    };
    past(x, rect.x, rect.width, left).hypot(past(y, rect.y, rect.height, top)) <= radius
}

/// A group as a tree holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub(crate) group: Group,
    /// What cuts it from outside, in what holds it.
    pub(crate) outer: Option<Rect>,
}
