//! Q14 of the contract: a group turned, slanted, scaled and cut by a shape, drawn by the GPU, then
//! asked at each pixel which element lies there: a press lands where it shows, and the box given
//! contains what shows.

#[expect(dead_code, reason = "this file reads targets of floats alone")]
mod common;

use common::Bare;
use slime_color::LinearColor;
use uwui::group::Group;
use uwui::host::{TargetId, TargetSize};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::tree::{Element, ElementId, FrameStats, RootSettings, Ui};
use uwui_render::UiRenderer;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SIDE: u32 = 360;
const MAIN: TargetId = TargetId::MAIN;

/// Ten placements: seven turns, a slant, a scale with a shift, and all at once.
fn placements() -> Vec<Group> {
    let shape = Some([60.0, 10.0, 60.0, 10.0]);
    let turned = |turn| Group {
        turn,
        shape,
        ..Group::default()
    };
    let mut all: Vec<Group> = [0.0, 7.0, 30.0, 45.0, 90.0, 133.0, 260.0]
        .map(turned)
        .to_vec();
    all.push(Group {
        slant: [25.0, 0.0],
        ..turned(0.0)
    });
    all.push(Group {
        scale: [1.5, 0.7],
        shift: [30.0, -20.0],
        ..turned(0.0)
    });
    all.push(Group {
        slant: [-10.0, 15.0],
        scale: [-1.2, 0.9],
        shift: [-15.0, 25.0],
        ..turned(211.0)
    });
    all
}

/// The color that says the cell `at`.
fn color(at: usize) -> LinearColor {
    LinearColor::rgba(at as f32 / 32.0, 1.0, 0.0, 1.0)
}

struct Scene {
    ui: Ui,
    group: ElementId,
    /// Each cell, whose color says its place.
    cells: Vec<ElementId>,
}

/// Twelve cells in a group, one of which holds a group of its own, in a box that scrolls and cuts
/// them, at `scale`.
fn scene(scale: f32) -> Scene {
    let mut ui = Ui::new(Fonts::new());
    ui.set_target_size(MAIN, TargetSize::new([SIDE, SIDE], scale).expect("a size"));
    let root = ui.add_root("root", RootSettings::on(MAIN), |s| s);
    let sized = move |width: f32, height: f32| {
        Element::container().style(move |s| {
            s.direction(FlexDirection::Column)
                .width(Dimension::Pixels(width / scale))
                .height(Dimension::Pixels(height / scale))
                .shrink(0.0)
        })
    };
    ui.build(root, 1, |children| {
        let view = Element::scroll().style(|s| {
            s.width(Dimension::Pixels(300.0 / scale))
                .height(Dimension::Pixels(320.0 / scale))
                .direction(FlexDirection::Column)
        });
        children.add("view", view, |view| {
            view.add("above", sized(10.0, 90.0), |_| {});
            let group = sized(240.0, 180.0).group(placements()[0]);
            view.add("group", group, |rows| {
                for row in 0..3_usize {
                    let line = sized(240.0, 60.0).style(|s| s.direction(FlexDirection::Row));
                    rows.add(row as u64, line, |line| {
                        for column in 0..4_usize {
                            let at = row * 4 + column + 1;
                            let cell = sized(60.0, 60.0).style(|s| s.background(color(at)));
                            line.add(column as u64, cell, |cell| {
                                if at == 6 {
                                    let inner = sized(30.0, 30.0)
                                        .style(|s| s.background(color(13)))
                                        .group(Group {
                                            turn: 20.0,
                                            shift: [10.0 / scale, 12.0 / scale],
                                            ..Group::default()
                                        });
                                    cell.add("inner", inner, |_| {});
                                }
                            });
                        }
                    });
                }
            });
            view.add("below", sized(10.0, 200.0), |_| {});
        });
    });
    let path = |ui: &Ui, path: &str| ui.element_by_path(path).unwrap_or_else(|| panic!("{path}"));
    let mut cells: Vec<ElementId> = (0..12)
        .map(|at| path(&ui, &format!("root/view/group/#{}/#{}", at / 4, at % 4)))
        .collect();
    cells.push(path(&ui, "root/view/group/#1/#1/inner"));
    let group = path(&ui, "root/view/group");
    Scene { ui, group, cells }
}

struct Seen {
    /// Pixels asked, of the group and beside it.
    on: usize,
    beside: usize,
    stats: FrameStats,
}

/// Draws the scene, then asks it at the middle of each pixel whose neighbours have its color.
fn compare(gpu: &Bare, renderer: &mut UiRenderer, scene: &mut Scene, name: &str) -> Seen {
    let (list, stats) = scene.ui.frame(MAIN);
    let fonts = Fonts::new();
    let target = gpu.target("group", SIDE, SIDE, FORMAT);
    gpu.record(|context| renderer.draw(context, &fonts, &list, |_| None, &target))
        .expect("drawn");
    let image = gpu.read_floats(&target);
    if let Ok(folder) = std::env::var("GROUP_PICTURES") {
        let mut ppm = format!("P6 {SIDE} {SIDE} 255\n").into_bytes();
        for pixel in image.pixels.chunks(4) {
            ppm.extend([pixel[0], pixel[1], pixel[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        std::fs::write(format!("{folder}/{name}.ppm"), ppm).expect("written");
    }
    let pixel = |x: u32, y: u32| {
        let at = ((y * SIDE + x) * 4) as usize;
        [0, 1, 2].map(|channel| image.pixels[at + channel])
    };
    let (mut on, mut beside) = (0, 0);
    for y in 1..SIDE - 1 {
        for x in 1..SIDE - 1 {
            let here = pixel(x, y);
            let same = (0..9).all(|at| pixel(x + at % 3 - 1, y + at / 3 - 1) == here);
            // Blue is the scroll bar's.
            if !same || here[2] > 0.0 {
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let hit = scene.ui.element_at(MAIN, px, py);
            if here[1] == 0.0 {
                beside += 1;
                let held = hit.is_some_and(|hit| hit == scene.group || scene.cells.contains(&hit));
                assert!(!held, "{name}: {px} {py} shows nothing");
                continue;
            }
            on += 1;
            let shown = scene.cells[(here[0] * 32.0).round() as usize - 1];
            assert_eq!(hit, Some(shown), "{name}: {px} {py}");
            let box_of = scene.ui.rect(shown).expect("there");
            let inside = px > box_of.x
                && py > box_of.y
                && px < box_of.x + box_of.width
                && py < box_of.y + box_of.height;
            assert!(inside, "{name}: {px} {py} out of {box_of:?}");
        }
    }
    Seen { on, beside, stats }
}

#[test]
fn a_press_lands_where_it_shows_at_ten_placements() {
    let gpu = Bare::new();
    let mut renderer = UiRenderer::with_budget(&gpu.device, &gpu.queue, FORMAT, 1 << 20)
        .expect("the renderer is created");
    for scale in [1.0, 1.25] {
        let mut scene = scene(scale);
        for scroll in [0.0, 40.0] {
            let view = scene.ui.element_by_path("root/view").expect("there");
            scene.ui.scroll_to(view, [0.0, scroll]);
            for (at, placement) in placements().into_iter().enumerate() {
                scene.ui.set_group(scene.group, Some(placement));
                let name = format!("scale {scale}, scroll {scroll}, placement {at}");
                let seen = compare(&gpu, &mut renderer, &mut scene, &name);
                // Enough of both to mean something.
                assert!(seen.on > 15_000 && seen.beside > 40_000, "{name}");
                // A move lays out and draws nothing again.
                if at > 0 {
                    let did = (seen.stats.layouts, seen.stats.painted, seen.stats.styled);
                    assert_eq!(did, (0, 0, 0), "{name}");
                }
            }
        }
    }
}
