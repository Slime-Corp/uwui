//! A frame of a timeline with many clips in view, each an element, beside the same drawn by one
//! element: still, all changed, and scrolled.

use std::rc::Rc;
use std::time::Duration;

use uwui::Rect;
use uwui::behaviour::{Behaviour, Boxed, DrawCx, KindSpec, LayOut, MeaningCx, MountCx, World};
use uwui::host::{TargetId, TargetSize};
use uwui::style::Dimension;
use uwui::text::TextBounds;
use uwui::tree::{Element, ElementId, Key, Role, RootSettings, Ui};
use uwui_e1_widgets::timeline::{Clip, Placed, Timeline};

use crate::allocations::counted;
use crate::draws::Draws;
use crate::{fonts, set_font, shares, timed};

const SIZE: [u32; 2] = [3840, 2160];
const FRAMES: usize = 400;
/// The clips in view: tracks by columns, the last a track and a half wide of text each.
const SHOWN: [(u32, u32); 6] = [(10, 10), (20, 25), (25, 40), (40, 50), (50, 60), (50, 100)];

/// The clips of a timeline drawn by one element, which is no reader's and no agent's to act on.
#[derive(Clone, Debug, PartialEq)]
struct Flat {
    clips: Rc<[(Placed, String)]>,
    track: f32,
    beat: f32,
    scrolled: f32,
}

static FLAT: KindSpec = KindSpec::new("measure.flat");

impl Behaviour for Flat {
    type State = ();

    const KIND: &'static KindSpec = &FLAT;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let content = cx.content();
        let look = cx.text_look().clone();
        let view = Rect::new(0.0, 0.0, content.width, content.height);
        for (clip, name) in self.clips.iter() {
            let x = clip.start as f32 * self.beat - self.scrolled;
            let y = clip.track as f32 * self.track;
            let at = Rect::new(x, y, clip.length as f32 * self.beat, self.track);
            if at.x + at.width <= view.x || at.x >= view.width || at.y >= view.height {
                continue;
            }
            let at = Rect::new(content.x + at.x, content.y + at.y, at.width, at.height);
            cx.fill(at, 3.0, slime_color::LinearColor::rgba(0.2, 0.4, 0.8, 1.0));
            let layout = cx.lay_out(name, &look.style, TextBounds::default());
            cx.clipped(at, |cx| {
                cx.text([at.x + 4.0, at.y + 2.0], layout, look.color)
            });
        }
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
    }
}

struct Song {
    ui: Ui,
    root: ElementId,
    clips: Vec<Placed>,
    /// Twice as many columns as show, so that it scrolls.
    columns: u32,
    track: f32,
    beat: f32,
    revision: u64,
    flat: bool,
    scrolled: f32,
}

impl Song {
    fn new(tracks: u32, columns: u32, flat: bool) -> Self {
        let mut ui = Ui::new(fonts());
        set_font(&mut ui);
        let size = TargetSize::new(SIZE, 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let clips = (0..tracks * columns * 2).map(|at| Placed {
            key: Key::from(u64::from(at)),
            track: at / (columns * 2),
            start: f64::from(at % (columns * 2)) * 4.0,
            length: 3.75,
        });
        Self {
            ui,
            root,
            clips: clips.collect(),
            columns,
            track: SIZE[1] as f32 / tracks as f32,
            beat: SIZE[0] as f32 / columns as f32 / 4.0,
            revision: 0,
            flat,
            scrolled: 0.0,
        }
    }

    fn build(&mut self) {
        let fills = |element: Element| {
            element.style(|s| {
                s.width(Dimension::Share(1.0))
                    .height(Dimension::Share(1.0))
                    .shrink(0.0)
            })
        };
        if self.flat {
            let clips = self
                .clips
                .iter()
                .map(|clip| (clip.clone(), format!("Clip {}", clip.key)));
            let flat = Flat {
                clips: clips.collect(),
                track: self.track,
                beat: self.beat,
                scrolled: self.scrolled,
            };
            self.ui.build(self.root, self.revision, |children| {
                children.add("song", fills(Element::behaviour(flat)), |_| {});
            });
            return;
        }
        let clips: Rc<[Placed]> = self.clips.iter().cloned().collect();
        self.ui.build(self.root, self.revision, |children| {
            let song = Timeline {
                name: "Song".to_owned(),
                clips: Rc::clone(&clips),
                tracks: (SIZE[1] as f32 / self.track).round() as u32,
                track: self.track,
                beat: self.beat,
            };
            children.add("song", fills(Element::from(song)), |rows| {
                for key in rows.wanted() {
                    let &Key::Index(at) = &key else {
                        unreachable!("each is a number")
                    };
                    let placed = &clips[at as usize];
                    let clip = Clip {
                        name: format!("Clip {at}"),
                        start: placed.start,
                        length: placed.length,
                        beat: self.beat,
                    };
                    rows.add(key, Element::from(clip), |_| {});
                }
            });
        });
    }

    /// Every clip moves by a little, back and forth.
    fn change(&mut self, at: usize) {
        let by = if at % 2 == 0 { 0.125 } else { -0.125 };
        self.clips.iter_mut().for_each(|clip| clip.start += by);
        self.revision += 1;
    }

    /// The view goes by 24 pixels, so that some clips leave it and others come.
    fn scroll(&mut self, at: usize) {
        let period = (SIZE[0] / 24) as usize;
        let step = at % (2 * period);
        let to = 24.0 * step.min(2 * period - step) as f32;
        if self.flat {
            self.scrolled = to;
            self.revision += 1;
        } else {
            let song = self.ui.element_by_path("main/song").expect("there");
            self.ui.scroll_to(song, [to, 0.0]);
        }
    }
}

pub fn run() {
    println!(
        "a timeline at {} x {}, {FRAMES} frames of each kind; budget 1.5 ms",
        SIZE[0], SIZE[1]
    );
    let mut draws = Draws::new(SIZE);
    for (tracks, columns) in SHOWN {
        for flat in [false, true] {
            let mut song = Song::new(tracks, columns, flat);
            for _ in 0..4 {
                song.build();
                song.ui.frame(TargetId::MAIN);
            }
            println!(
                "{} clips in view, {}",
                tracks * song.columns,
                if flat {
                    "drawn by one element"
                } else {
                    "each an element"
                }
            );
            for kind in ["still", "all changed", "scrolled"] {
                let mut frame = |at: usize| {
                    match kind {
                        "all changed" => song.change(at),
                        "scrolled" => song.scroll(at),
                        _ => {}
                    }
                    let ((), building) = timed(|| song.build());
                    let ((list, stats), framing) = timed(|| song.ui.frame(TargetId::MAIN));
                    let (drawing, items) = draws.draw(&song.ui, &list);
                    (building, framing, drawing, song.ui.phases(), stats, items)
                };
                for at in 0..50 {
                    frame(at);
                }
                let mut wholes = Vec::new();
                let mut parts: [Vec<Duration>; 7] = Default::default();
                for at in 0..FRAMES {
                    let (building, framing, drawing, phases, ..) = frame(50 + at);
                    wholes.push(building + framing + drawing);
                    let each = [
                        building,
                        phases.styles,
                        phases.behaviours,
                        phases.layout,
                        phases.paint,
                        phases.gather,
                        drawing,
                    ];
                    parts
                        .iter_mut()
                        .zip(each)
                        .for_each(|(part, took)| part.push(took));
                }
                let whole = shares(&mut wholes);
                let [build, styles, asked, layout, paint, gather, drawing] =
                    parts.each_mut().map(|part| shares(part)[0]);
                let ((_, _, _, _, stats, items), taken) = counted(|| frame(50 + FRAMES));
                println!(
                    "  {kind}: {:.3} ms, 90th percentile {:.3} (build {build:.3}, styles \
                     {styles:.3}, behaviours {asked:.3}, layout {layout:.3}, paint {paint:.3}, \
                     gather {gather:.3}, renderer {drawing:.3}); {} drawn, {items} items, {} allocations",
                    whole[0], whole[1], stats.painted, taken.calls
                );
            }
        }
    }
}
