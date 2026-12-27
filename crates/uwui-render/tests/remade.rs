//! Q16 of the contract, on the GPU: an interface that panicked goes, another draws the same bytes,
//! through the same renderer or one made again, on the same device or on another.

#[expect(dead_code, reason = "this file reads targets of bytes alone")]
mod common;

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use common::Bare;
use slime_color::LinearColor;
use uwui::behaviour::{Behaviour, DrawCx, KindSpec, LaidCx, Lent, MeaningCx, MountCx};
use uwui::display::DisplayList;
use uwui::host::{TargetId, TargetSize};
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::tree::{Element, RootSettings, Ui};
use uwui_render::UiRenderer;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SIDE: u32 = 200;
const MAIN: TargetId = TargetId::MAIN;

/// Every sign of each, so that glyphs of the same number are in both fonts.
const LATIN: &str = "!\"#$%&'()*+,-./ 0123456789:;<=>? @ABCDEFGHIJKLMNO";
const HEBREW: &str = "אבגדהוזחטיךכ לםמןנסעףפץצקרשת";

thread_local! {
    static THROW: Cell<bool> = const { Cell::new(false) };
}

/// A widget that panics as it draws, once told.
#[derive(Clone, Debug, PartialEq)]
struct Bomb(u64);

static KIND: KindSpec = KindSpec::new("e1.bomb");

impl Behaviour for Bomb {
    type State = ();
    const KIND: &'static KindSpec = &KIND;
    fn mount(&self, _: &mut MountCx<'_>) {}
    fn laid_out(&self, _: &mut Lent<'_, ()>, _: &mut LaidCx<'_>) {}
    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {
        if THROW.get() {
            std::panic::panic_any("meant");
        }
    }
    fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
}

/// An interface of `words` in the font of `file`.
fn interface(file: &str, words: &str) -> Ui {
    let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    let mut fonts = Fonts::new();
    fonts
        .register(std::fs::read(path).expect("the test font"))
        .expect("a font");
    let mut ui = Ui::new(fonts);
    ui.set_target_size(MAIN, TargetSize::new([SIDE, SIDE], 1.0).expect("a size"));
    let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
    build(&mut ui, root, 1, words);
    ui
}

fn build(ui: &mut Ui, root: uwui::tree::ElementId, revision: u64, words: &str) {
    ui.build(root, revision, |children| {
        let words = Element::label(words.to_owned()).style(|s| {
            s.text_color(LinearColor::WHITE)
                .fonts(vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()])
                .background(LinearColor::rgba(0.1, 0.2, 0.3, 1.0))
        });
        children.add("words", words, |_| {});
        let bomb = Element::behaviour(Bomb(revision)).style(|s| {
            s.width(Dimension::Pixels(10.0))
                .height(Dimension::Pixels(revision as f32))
        });
        children.add("bomb", bomb, |_| {});
    });
}

fn drawn(gpu: &Bare, renderer: &mut UiRenderer, ui: &Ui, list: &DisplayList) -> Vec<u8> {
    let target = gpu.target("interface", SIDE, SIDE, FORMAT);
    gpu.record(|context| renderer.draw(context, ui.fonts(), list, |_| None, &target))
        .expect("drawn");
    gpu.read_bytes(&target).pixels
}

fn renderer(gpu: &Bare) -> UiRenderer {
    UiRenderer::new(&gpu.device, &gpu.queue, FORMAT).expect("made")
}

#[test]
fn another_interface_draws_the_same_bytes_whatever_was_lost() {
    let gpu = Bare::new();
    let mut shared = renderer(&gpu);
    // Alone, each with a renderer of its own.
    let mut latin = interface("NotoSans.ttf", LATIN);
    let mut hebrew = interface("NotoSansHebrew.ttf", HEBREW);
    let (latin_list, _) = latin.frame(MAIN);
    let (hebrew_list, _) = hebrew.frame(MAIN);
    let latin_alone = drawn(&gpu, &mut renderer(&gpu), &latin, &latin_list);
    let hebrew_alone = drawn(&gpu, &mut renderer(&gpu), &hebrew, &hebrew_list);
    assert_ne!(latin_alone, hebrew_alone);
    assert!(latin_alone.chunks(4).any(|pixel| pixel[0] > 200), "letters");
    // Through one that both share, each its own fonts.
    assert_eq!(drawn(&gpu, &mut shared, &latin, &latin_list), latin_alone);
    assert_eq!(
        drawn(&gpu, &mut shared, &hebrew, &hebrew_list),
        hebrew_alone
    );
    // One panics in the middle of its frame, and goes.
    let root = latin.element_by_path("main").expect("there");
    build(&mut latin, root, 2, "Allow");
    THROW.set(true);
    catch_unwind(AssertUnwindSafe(|| latin.frame(MAIN))).expect_err("it panics");
    THROW.set(false);
    assert_eq!(latin.close(), 0);
    // The other, asked again, through the same renderer, then one made again.
    let (list, _) = hebrew.frame(MAIN);
    assert_eq!(drawn(&gpu, &mut shared, &hebrew, &list), hebrew_alone);
    drop(shared);
    assert_eq!(
        drawn(&gpu, &mut renderer(&gpu), &hebrew, &list),
        hebrew_alone
    );
    // One made since, as the first was.
    let mut again = interface("NotoSans.ttf", LATIN);
    let (list, _) = again.frame(MAIN);
    let mut shared = renderer(&gpu);
    assert_eq!(drawn(&gpu, &mut shared, &again, &list), latin_alone);
    // The device lost: the interfaces are not touched, and draw the same on another.
    gpu.lose();
    drop(shared);
    let gpu = Bare::new();
    let mut shared = renderer(&gpu);
    assert_eq!(drawn(&gpu, &mut shared, &again, &list), latin_alone);
    let (list, stats) = hebrew.frame(MAIN);
    assert_eq!(
        (stats.layouts, stats.painted),
        (0, 0),
        "nothing is made again"
    );
    assert_eq!(drawn(&gpu, &mut shared, &hebrew, &list), hebrew_alone);
}
