//! The tree laid out by taffy's flexbox and grid, through its traits on the tree's own arena, in
//! pixels of the screen, then mirrored for a root that lays its lines out from right to left.
//!
//! taffy does not see a list's rows: each is laid out alone, at the list's width and the height
//! of a row, and placed from its number, so that a list costs what it shows, and a change in its
//! rows lays nothing else out again.

use taffy::prelude::{
    AvailableSpace, Dimension as TaffyDimension, LengthPercentage, LengthPercentageAuto, Size,
};
use taffy::{Overflow, Point};

use crate::Rect;
use crate::style::{
    Align, Dimension, Display, FlexDirection, GridPlace, Justify, LayoutStyle, Sides, Track,
};
use crate::text::TextBounds;
use crate::tree::{ElementId, Key, Kind, LayoutDirection, RootBox, Ui, Visits};

mod taffy_tree;

use taffy_tree::Tree;

/// Lays out `root` and what lies below it: their styles converted where they changed, taffy run
/// from the root, the rows of its lists laid out, then every element placed. Gives its lists, and
/// adds what it visits to `visits`.
pub(crate) fn lay_out(ui: &mut Ui, root: ElementId, visits: &mut Visits) -> Vec<ElementId> {
    let Some(settings) = ui.root_box(root) else {
        return Vec::new();
    };
    let scale = settings.scale;
    visits.layout += convert(ui, root, None, settings);
    let available = Size {
        width: AvailableSpace::Definite(settings.size[0] * scale),
        height: AvailableSpace::Definite(settings.size[1] * scale),
    };
    visits.layout += Tree::lay_out(ui, scale, [root], available);
    // A section that starts to open was laid out open, to measure the height that it grows to:
    // laid out again at the height that it starts from.
    if ui.measure_reveals(root) {
        visits.layout += convert(ui, root, None, settings);
        visits.layout += Tree::lay_out(ui, scale, [root], available);
    }
    let lists = lists(ui, root, visits);
    for &list in &lists {
        lay_out_rows(ui, list, settings, visits);
    }
    // A layer is placed once its content is laid out, beside what it stands beside.
    let settings = ui.place_layer(root).unwrap_or(settings);
    let origin = settings.origin.map(|at| at * scale);
    visits.places += place(ui, (root, origin[0], origin[1], None), settings);
    lists
}

/// Lays out the rows of the list `list` again, with the rows of the lists that they hold, and
/// places them: they changed, and nothing else did. Gives those lists, `list` first, and adds what
/// it visits to `visits`.
pub(crate) fn lay_out_list(ui: &mut Ui, list: ElementId, visits: &mut Visits) -> Vec<ElementId> {
    let Some(settings) = ui.root_box(list) else {
        return Vec::new();
    };
    let row_pixels = ui.row_pixels(list);
    for row in ui.children(list).to_vec() {
        visits.layout += convert(ui, row, row_pixels, settings);
    }
    // Each list after the one that holds it, whose rows give it its box.
    let lists = lists(ui, list, visits);
    for &list in &lists {
        lay_out_rows(ui, list, settings, visits);
    }
    place_below(ui, list, visits);
    lists
}

/// The lists below `id`, itself included.
fn lists(ui: &Ui, id: ElementId, visits: &mut Visits) -> Vec<ElementId> {
    let mut lists = Vec::new();
    let mut stack = vec![id];
    while let Some(at) = stack.pop() {
        let Some(node) = ui.node(at) else {
            continue;
        };
        visits.layout += 1;
        if matches!(node.element.kind, Kind::List { .. }) {
            lists.push(at);
        }
        stack.extend(node.children.iter().copied());
    }
    lists
}

/// Converts the styles of `start` and the elements below it that changed into taffy's, `start`
/// being a row of `row_pixels` pixels of the screen when given. Gives how many elements it visited.
fn convert(ui: &mut Ui, start: ElementId, row_pixels: Option<f32>, settings: RootBox) -> usize {
    let scale = settings.scale;
    let mut visited = 0;
    let mut stack = vec![(start, row_pixels, false)];
    while let Some((id, row_pixels, forced)) = stack.pop() {
        let header = section_header(ui, id, scale);
        let header_box = header_box_height(ui, id, settings);
        let room = field_room(ui, id, scale);
        let panel = split_panel(ui, id);
        let revealed = ui.reveal_height(id);
        let fits = ui.fits_content(id);
        let floating = ui.floating_size(id);
        let Some(node) = ui.node_mut(id) else {
            continue;
        };
        visited += 1;
        if forced {
            node.cache.clear();
        }
        if node.changed.layout || forced {
            let mut style = taffy_style(&node.style.layout, scale);
            if let Some(row_pixels) = row_pixels {
                style.size = Size {
                    width: TaffyDimension::percent(1.0),
                    height: TaffyDimension::length(row_pixels),
                };
            }
            // A root is as large as its surface, but a layer that takes the size of its content,
            // and a floating one, of its own size, as tall as its content where its panel is
            // folded.
            if let Some(size) = floating {
                let length = |side: Option<f32>| {
                    side.map_or(TaffyDimension::auto(), |side| {
                        TaffyDimension::length(side * scale)
                    })
                };
                style.size = Size {
                    width: length(size[0]),
                    height: length(size[1]),
                };
            } else if node.root.is_some() && !fits {
                style.size = Size {
                    width: TaffyDimension::length(settings.size[0] * scale),
                    height: TaffyDimension::length(settings.size[1] * scale),
                };
            }
            // A floating panel fills its layer, as tall as its bar once folded.
            if let Kind::FloatingPanel { .. } = node.element.kind {
                style.size = Size {
                    width: TaffyDimension::percent(1.0),
                    height: if node.state.expanded {
                        TaffyDimension::percent(1.0)
                    } else {
                        TaffyDimension::auto()
                    },
                };
            }
            // A section's header lies above its children, within its padding.
            if let Some(header) = header {
                let top = style.padding.top.into_raw().value();
                style.padding.top = LengthPercentage::length(top + header);
            }
            // The box of a section's header lies in the header, at the end of its line, out of
            // the flow of what the section holds.
            // Sized as the header is tall, and placed at its end once its section is laid out.
            if let Some(height) = header_box {
                style.position = taffy::Position::Absolute;
                style.size.height = TaffyDimension::length(height);
            }
            // A field's marks and prefix lie before and after its text, within its padding.
            if let Some([start, end]) = room {
                let (start, end) = match settings.direction {
                    LayoutDirection::LeftToRight => (start, end),
                    LayoutDirection::RightToLeft => (end, start),
                };
                let left = style.padding.left.into_raw().value();
                let right = style.padding.right.into_raw().value();
                style.padding.left = LengthPercentage::length(left + start);
                style.padding.right = LengthPercentage::length(right + end);
            }
            if let Kind::Split { side_by_side, .. } = node.element.kind {
                let handle = node.style.control.size * scale / 2.0;
                set_panels(&mut style, side_by_side, handle);
            }
            match panel {
                Some(Panel::First(share)) => {
                    style.flex_basis = TaffyDimension::percent(share);
                    style.flex_grow = 0.0;
                    style.flex_shrink = 1.0;
                }
                Some(Panel::Second) => {
                    style.flex_basis = TaffyDimension::length(0.0);
                    style.flex_grow = 1.0;
                    style.flex_shrink = 1.0;
                }
                None => {}
            }
            // A section that grows or shrinks takes its height now, what it holds cut to it.
            if let Some(height) = revealed {
                style.size.height = TaffyDimension::length(height);
                style.overflow.y = Overflow::Hidden;
            }
            // A box that scrolls, as CSS's `overflow: hidden`, is as small as its style lets it,
            // whatever its content.
            if matches!(node.element.kind, Kind::Scroll | Kind::List { .. }) {
                style.overflow = Point {
                    x: Overflow::Hidden,
                    y: Overflow::Hidden,
                };
            }
            node.taffy = style;
        }
        let is_list = matches!(node.element.kind, Kind::List { .. });
        let changed = node.changed.layout;
        let children = node.children.clone();
        let rows = if is_list { ui.row_pixels(id) } else { None };
        // A list that changed may have changed the height of its rows, and a section the height
        // of its header, which the box of its header takes.
        let forced = rows.is_some() && changed;
        let header = changed
            && ui.node(id).is_some_and(|node| {
                matches!(
                    node.element.kind,
                    Kind::Section { .. } | Kind::FloatingPanel { .. }
                )
            });
        for child in children {
            let held = header
                && ui
                    .node(child)
                    .is_some_and(|child| matches!(child.element.kind, Kind::SectionHeader));
            stack.push((child, rows, forced || held));
        }
    }
    visited
}

/// Makes `style` that of two panels and a handle: the panels in a row, or in a column, the handle
/// the gap of `handle` pixels between them; the first takes its share, the second the rest, the
/// others nothing.
fn set_panels(style: &mut taffy::Style, side_by_side: bool, handle: f32) {
    style.display = taffy::Display::Flex;
    style.flex_direction = if side_by_side {
        taffy::FlexDirection::Row
    } else {
        taffy::FlexDirection::Column
    };
    style.align_items = taffy::AlignItems::STRETCH;
    let handle = LengthPercentage::length(handle);
    style.gap = Size {
        width: handle,
        height: handle,
    };
}

/// What a panel of two panels and a handle takes.
enum Panel {
    /// The first panel, which takes this share of their length.
    First(f32),
    /// The second, which takes the rest.
    Second,
}

/// What `id` takes as a panel of two panels and a handle; none for an element that is no such
/// panel. A child past the second is folded, its style of no display (`Ui::folded`).
fn split_panel(ui: &Ui, id: ElementId) -> Option<Panel> {
    let parent = ui.node(id)?.parent?;
    let share = ui.split_share(parent)?;
    match ui.children(parent).iter().position(|&child| child == id)? {
        0 => Some(Panel::First(share)),
        1 => Some(Panel::Second),
        _ => None,
    }
}

/// How tall the box of a header `id` is, in pixels of the screen: its section's or floating panel's
/// header's height. None for another element, or a box of no such parent.
fn header_box_height(ui: &mut Ui, id: ElementId, settings: RootBox) -> Option<f32> {
    let node = ui.node(id)?;
    if !matches!(node.element.kind, Kind::SectionHeader) {
        return None;
    }
    let parent = node.parent?;
    section_header(ui, parent, settings.scale)
}

/// The height of the header of `id`, a section or a floating panel, in pixels of the screen at
/// `scale`: its title's, or its mark's where it is taller. None for another element.
fn section_header(ui: &mut Ui, id: ElementId, scale: f32) -> Option<f32> {
    let node = ui.node(id)?;
    let (Kind::Section { title, .. } | Kind::FloatingPanel { title, .. }) = &node.element.kind
    else {
        return None;
    };
    let title = title.clone();
    let text_style = node.style.text.style.clone();
    let mark = node.style.control.size * scale;
    let text = ui
        .texts
        .get(
            &mut ui.fonts,
            &title,
            &text_style,
            scale,
            TextBounds::default(),
        )
        .height()
        .ceil();
    Some(text.max(mark))
}

/// The room that the field `id` keeps before and after its text, in pixels of the screen at
/// `scale`: a field of search's magnifier and the mark that empties it, each a control's size and
/// half of one; a field of numbers' prefix and half a control's size after it, and the symbol of
/// its unit and half a control's size before it. None for another element.
fn field_room(ui: &mut Ui, id: ElementId, scale: f32) -> Option<[f32; 2]> {
    let node = ui.node(id)?;
    let control = node.style.control.size * scale;
    match &node.element.kind {
        Kind::TextField {
            search: true,
            multiline: false,
            ..
        } => Some([control * 1.5, control * 1.5]),
        Kind::NumberField { prefix, units, .. }
            if !prefix.is_empty() || crate::tree::expression::symbol(*units).is_some() =>
        {
            let (prefix, suffix, text_style) = (
                prefix.clone(),
                crate::tree::expression::symbol(*units),
                node.style.text.style.clone(),
            );
            let mut width = |text: &str| {
                if text.is_empty() {
                    return 0.0;
                }
                let width = ui
                    .texts
                    .get(
                        &mut ui.fonts,
                        text,
                        &text_style,
                        scale,
                        TextBounds::default(),
                    )
                    .width();
                width.ceil() + control / 2.0
            };
            Some([width(&prefix), width(suffix.unwrap_or_default())])
        }
        _ => None,
    }
}

/// Lays out each row of the list `list` alone, at the list's width and the height of a row.
fn lay_out_rows(ui: &mut Ui, list: ElementId, settings: RootBox, visits: &mut Visits) {
    let Some(row_pixels) = ui.row_pixels(list) else {
        return;
    };
    let Some(node) = ui.node(list) else {
        return;
    };
    let width = node.layout.content_box_width();
    let rows = node.children.clone();
    let available = Size {
        width: AvailableSpace::Definite(width),
        height: AvailableSpace::Definite(row_pixels),
    };
    visits.layout += Tree::lay_out(ui, settings.scale, rows, available);
}

/// Places `id` and the elements below it again, without laying them out: its content scrolled,
/// or its rows laid out again. Adds what it visits to `visits`.
pub(crate) fn place_below(ui: &mut Ui, id: ElementId, visits: &mut Visits) {
    let Some(settings) = ui.root_box(id) else {
        return;
    };
    let across = mirror(ui, id, settings);
    let Some(node) = ui.node(id) else {
        return;
    };
    // Where its parent's content starts, before the mirror.
    let left = match settings.direction {
        LayoutDirection::LeftToRight => node.rect.x,
        LayoutDirection::RightToLeft => across - node.rect.x - node.rect.width,
    };
    let start = (
        id,
        left - node.layout.location.x,
        node.rect.y - node.layout.location.y,
        node.clip,
    );
    visits.places += place(ui, start, settings);
}

/// The line across which the root of `id`, of `settings`, mirrors what it lays out from right to
/// left, in pixels of its surface: twice its place plus its width, as wide as its surface, or as its
/// content for a layer that takes the size of its content. Laying out and placing again after a
/// scroll mirror across the same line.
fn mirror(ui: &Ui, id: ElementId, settings: RootBox) -> f32 {
    let scale = settings.scale;
    let width = ui
        .root_of(id)
        .and_then(|root| ui.node(root))
        .map_or(settings.size[0] * scale, |root| root.layout.size.width);
    2.0 * settings.origin[0] * scale + width
}

/// Places the element of `start`, its parent's content starting at `start`'s point and cut to its
/// rectangle, and the elements below it: each element's box on its root, from its layout and
/// those of its ancestors, the content of a box that scrolls and of a list moved by its scroll,
/// kept within the content; the whole mirrored for a root that lays its lines out from right to
/// left; and the rectangle each is cut to, by the boxes that scroll above it. An element whose
/// box or cut moves is drawn again. Gives how many elements it visited.
fn place(ui: &mut Ui, start: (ElementId, f32, f32, Option<Rect>), settings: RootBox) -> usize {
    let mut visited = 0;
    let (scale, direction) = (settings.scale, settings.direction);
    let across = mirror(ui, start.0, settings);
    let mut stack = vec![start];
    // The elements that moved, or whose cut changed, which changes where they show to whoever
    // reads what the interface means; a root whose box changed, what shows of all it holds.
    let mut moved = Vec::new();
    let mut titled = Vec::new();
    while let Some((id, x, y, clip)) = stack.pop() {
        let Some(node) = ui.node_mut(id) else {
            continue;
        };
        visited += 1;
        node.changed.layout = false;
        let layout = node.layout;
        let (left, top) = (x + layout.location.x, y + layout.location.y);
        let mut rect = Rect::new(left, top, layout.size.width, layout.size.height);
        if direction == LayoutDirection::RightToLeft {
            rect.x = across - rect.x - rect.width;
        }
        if node.rect != rect || node.clip != clip {
            // The section whose header's box moved or changed its size draws its title again,
            // which leaves the box's room.
            if matches!(node.element.kind, Kind::SectionHeader)
                && node.rect.width != rect.width
                && let Some(parent) = node.parent
            {
                titled.push(parent);
            }
            let node = ui.node_mut(id).expect("placed above");
            node.rect = rect;
            node.clip = clip;
            node.changed.paint = true;
            moved.push((id, node.root.is_some()));
        }
        let Some(scroll) = ui.node(id).map(|node| node.scroll) else {
            continue;
        };
        let scroll = within(ui, id, scroll);
        let node = ui.node_mut(id).expect("found above");
        node.scroll = scroll;
        node.laid_scroll = node.scroll;
        // Content is cut inside the border, as CSS cuts it at the padding's edge.
        let border = node.style.paint.border_width * scale;
        let inside = Rect::new(
            rect.x + border,
            rect.y + border,
            (rect.width - 2.0 * border).max(0.0),
            (rect.height - 2.0 * border).max(0.0),
        );
        // The content scrolls by whole pixels, so that it is drawn as sharp as it stands.
        let scroll = node.scroll.map(|offset| (offset * scale).round());
        let (content_x, content_y, inner) = match node.element.kind {
            Kind::Scroll => (
                left - scroll[0],
                top - scroll[1],
                Some(intersect(clip, inside)),
            ),
            Kind::List { .. } => (left, top, Some(intersect(clip, inside))),
            // A section that grows or shrinks cuts what it holds to its height now.
            Kind::Section { .. } if node.reveal.is_some() => {
                (left, top, Some(intersect(clip, inside)))
            }
            _ => (left, top, clip),
        };
        stack.extend(
            node.children
                .iter()
                .map(|&child| (child, content_x, content_y, inner)),
        );
        // The box of a section's header at the end of the header's line, out of the flow; laid
        // out from left to right, its end on the right, which a root from right to left mirrors.
        if matches!(
            node.element.kind,
            Kind::Section { .. } | Kind::FloatingPanel { .. }
        ) {
            let padding = node.style.layout.padding;
            let border = node.style.paint.border_width * scale;
            // As the header's box lies: within the padding above, to the content's end.
            let (end, top, width) = (
                border + padding.end * scale,
                padding.top * scale,
                layout.size.width,
            );
            for child in node.children.clone() {
                let Some(held) = ui.node_mut(child) else {
                    continue;
                };
                if matches!(held.element.kind, Kind::SectionHeader) {
                    held.layout.location.x = width - end - held.layout.size.width;
                    held.layout.location.y = top;
                }
            }
        }
        if let Some(row_pixels) = ui.row_pixels(id) {
            place_rows(ui, id, row_pixels, scroll[1]);
        }
    }
    mark_moved(ui, &moved);
    for section in titled {
        ui.mark_paint(section);
    }
    visited
}

/// Marks what the interface means changed for each element of `moved`, which moved or whose cut changed, all
/// that it holds with a root; a widget draws again around what lies in its slots.
fn mark_moved(ui: &mut Ui, moved: &[(ElementId, bool)]) {
    for &(id, root) in moved {
        if let Some(parent) = ui.node(id).and_then(|node| node.parent) {
            ui.moved_in(parent);
        }
        if root {
            ui.mark_place_below(id);
        } else {
            ui.mark_place(id);
        }
    }
}

/// Puts each row of the list `list` at its place in it, from its number: rows of `row_pixels`
/// pixels, scrolled by `scroll` pixels.
fn place_rows(ui: &mut Ui, list: ElementId, row_pixels: f32, scroll: f32) {
    let Some(node) = ui.node(list) else {
        return;
    };
    let padding = node.layout.padding;
    for child in node.children.clone() {
        let Some(row) = ui.node_mut(child) else {
            continue;
        };
        let number = match row.key {
            Key::Index(number) => number as f32,
            _ => 0.0,
        };
        let margin = row.layout.margin;
        row.layout.location.x = padding.left + margin.left;
        row.layout.location.y = padding.top + margin.top + number * row_pixels - scroll;
    }
}

/// `offset`, a scroll in logical pixels of `id`, kept within its content as last laid out: none
/// for an element that does not scroll.
pub(crate) fn within(ui: &Ui, id: ElementId, offset: [f32; 2]) -> [f32; 2] {
    let scale = ui.scale_of(id);
    let most = scroll_most(ui, id);
    [0, 1].map(|axis| offset[axis].clamp(0.0, most[axis] / scale))
}

/// How far the content of `id` scrolls at most, along x and y, in pixels of the screen, as it was
/// last laid out: 0 for an element that does not scroll, or whose content fits.
pub(crate) fn scroll_most(ui: &Ui, id: ElementId) -> [f32; 2] {
    let Some(node) = ui.node(id) else {
        return [0.0; 2];
    };
    let layout = &node.layout;
    match node.element.kind {
        Kind::Scroll => [layout.scroll_width(), layout.scroll_height()],
        Kind::List { rows, .. } => {
            let row_pixels = ui.row_pixels(id).unwrap_or(0.0);
            let height = rows as f32 * row_pixels + layout.padding.top + layout.padding.bottom;
            [0.0, (height - layout.size.height).max(0.0)]
        }
        _ => [0.0; 2],
    }
}

/// `rect` cut to `clip`, when there is one.
pub(crate) fn intersect(clip: Option<Rect>, rect: Rect) -> Rect {
    let Some(clip) = clip else {
        return rect;
    };
    let left = rect.x.max(clip.x);
    let top = rect.y.max(clip.y);
    let right = (rect.x + rect.width).min(clip.x + clip.width);
    let bottom = (rect.y + rect.height).min(clip.y + clip.height);
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

/// `style` as taffy reads it, its lengths in pixels of the screen at `scale`.
fn taffy_style(style: &LayoutStyle, scale: f32) -> taffy::Style {
    let length = |value: f32| LengthPercentage::length(value * scale);
    let sides = |sides: Sides| taffy::Rect {
        left: length(sides.start),
        right: length(sides.end),
        top: length(sides.top),
        bottom: length(sides.bottom),
    };
    let margin = |sides: Sides| taffy::Rect {
        left: LengthPercentageAuto::length(sides.start * scale),
        right: LengthPercentageAuto::length(sides.end * scale),
        top: LengthPercentageAuto::length(sides.top * scale),
        bottom: LengthPercentageAuto::length(sides.bottom * scale),
    };
    let dimension = |value: Dimension| match value {
        Dimension::Auto => TaffyDimension::auto(),
        Dimension::Pixels(pixels) => TaffyDimension::length(pixels * scale),
        Dimension::Share(share) => TaffyDimension::percent(share),
    };
    let size = |values: [Dimension; 2]| Size {
        width: dimension(values[0]),
        height: dimension(values[1]),
    };
    let bound = |value: Dimension| match value {
        Dimension::Auto => LengthPercentageAuto::auto(),
        Dimension::Pixels(pixels) => LengthPercentageAuto::length(pixels * scale),
        Dimension::Share(share) => LengthPercentageAuto::percent(share),
    };
    let bounds = |values: [Dimension; 2]| Size {
        width: bound(values[0]),
        height: bound(values[1]),
    };
    let align = |align: Align| match align {
        Align::Start => taffy::AlignItems::START,
        Align::End => taffy::AlignItems::END,
        Align::Center => taffy::AlignItems::CENTER,
        Align::Stretch => taffy::AlignItems::STRETCH,
    };
    let track = |track: Track| match track {
        Track::Pixels(pixels) => taffy::prelude::length(pixels * scale),
        Track::Fraction(share) => taffy::prelude::fr(share),
        Track::Auto => taffy::prelude::auto(),
    };
    let place = |place: GridPlace| {
        let span = taffy::prelude::span(place.span.max(1));
        taffy::Line {
            start: place.start.map_or(taffy::GridPlacement::Auto, |line| {
                taffy::prelude::line(i16::try_from(line).unwrap_or(i16::MAX))
            }),
            end: span,
        }
    };
    taffy::Style {
        display: match style.display {
            Display::Flex => taffy::Display::Flex,
            Display::Grid => taffy::Display::Grid,
            Display::None => taffy::Display::None,
        },
        flex_direction: match style.direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: if style.wrap {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        justify_content: match style.justify {
            Justify::Start => taffy::JustifyContent::START,
            Justify::End => taffy::JustifyContent::END,
            Justify::Center => taffy::JustifyContent::CENTER,
            Justify::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
            Justify::SpaceAround => taffy::JustifyContent::SPACE_AROUND,
            Justify::SpaceEvenly => taffy::JustifyContent::SPACE_EVENLY,
        },
        align_items: align(style.align_items),
        align_self: style.align_self.map(align),
        gap: Size {
            width: length(style.gap[1]),
            height: length(style.gap[0]),
        },
        padding: sides(style.padding),
        margin: margin(style.margin),
        size: size(style.size),
        min_size: bounds(style.min_size),
        max_size: bounds(style.max_size),
        flex_grow: style.grow,
        flex_shrink: style.shrink,
        flex_basis: dimension(style.basis),
        grid_template_columns: style.columns.iter().map(|&t| track(t)).collect(),
        grid_template_rows: style.rows.iter().map(|&t| track(t)).collect(),
        grid_column: place(style.column),
        grid_row: place(style.row),
        ..taffy::Style::default()
    }
}
