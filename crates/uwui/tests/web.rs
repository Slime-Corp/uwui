//! Tasks in a browser: the same calls as on a desktop, on the page's one thread, where a callback of the
//! page's sends in place of a thread's. `scripts/check.sh web` runs it in Chromium without a screen.
//!
//! The host here is the least that a page needs: the browser's clock, its timer for the next wake, its
//! animation frames for the frames, and a waker.

#![cfg(target_family = "wasm")]

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Wake, Waker};
use std::time::Duration;

use js_sys::futures::JsFuture;
use js_sys::{Function, Promise};
use uwui::host::{TargetId, TargetSize};
use uwui::live::LiveValue;
use uwui::signals::Signal;
use uwui::tasks::{channel, next_frame, sleep, spawn};
use uwui::text::Fonts;
use uwui::time::{FrameShown, FrameSource, Instant};
use uwui::tree::{Children, Element, Kind, RootSettings, Ui};
use wasm_bindgen::prelude::*;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

const MAIN: TargetId = TargetId::MAIN;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn milliseconds() -> f64;
    #[wasm_bindgen(js_name = setTimeout)]
    fn set_timeout(run: &Function, milliseconds: f64) -> JsValue;
    #[wasm_bindgen(js_name = requestAnimationFrame)]
    fn request_animation_frame(run: &Function) -> JsValue;
}

fn now() -> Instant {
    Instant::ZERO + Duration::from_secs_f64(milliseconds() / 1000.0)
}

/// Waits until the browser calls what `ask` is given.
async fn called(mut ask: impl FnMut(&Function)) {
    let promise = Promise::new(&mut |resolve, _| ask(&resolve));
    JsFuture::from(promise).await.expect("never refused");
}

/// Whether the interface asked for a step, and what waits to hear it.
#[derive(Default)]
struct Woken(Mutex<(bool, Option<Waker>)>);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        let mut held = self.0.lock().expect("one thread");
        held.0 = true;
        if let Some(waker) = held.1.take() {
            waker.wake();
        }
    }
}

struct Page {
    ui: Ui,
    woken: Arc<Woken>,
    frames: usize,
    wakes: usize,
}

impl Page {
    fn new(view: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut fonts = Fonts::new();
        fonts
            .register(include_bytes!("fonts/NotoSans.ttf").to_vec())
            .expect("a font");
        let mut ui = Ui::new(fonts);
        let woken = Arc::new(Woken::default());
        ui.set_waker(Waker::from(Arc::clone(&woken)));
        ui.set_clock(now);
        ui.set_now(now());
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        ui.view(root, view);
        Self {
            ui,
            woken,
            frames: 0,
            wakes: 0,
        }
    }

    /// Runs the page until `done`.
    async fn run_until(&mut self, done: impl Fn() -> bool) {
        while !done() {
            self.ui.set_now(now());
            self.ui.settle();
            if self.ui.needs_frame(MAIN) {
                called(|run| drop(request_animation_frame(run))).await;
                let shown = FrameShown::new(now(), FrameSource::Started);
                self.ui.set_frame_shown(MAIN, shown);
                let _ = self.ui.frame(MAIN);
                self.frames += 1;
            } else if !done() {
                self.rest().await;
                self.wakes += 1;
            }
        }
    }

    /// Waits for the interface's next wake, or for one that it is asked for.
    async fn rest(&self) {
        let wait = self.ui.next_wake().map(|at| at - now());
        let mut timer = pin!(async move {
            match wait {
                Some(wait) => {
                    // The browser's timer counts whole milliseconds, and would fire before the time.
                    let wait = (wait.as_secs_f64() * 1000.0).ceil();
                    called(|run| drop(set_timeout(run, wait))).await;
                }
                None => std::future::pending().await,
            }
        });
        poll_fn(|context| {
            let mut held = self.woken.0.lock().expect("one thread");
            if std::mem::take(&mut held.0) {
                return Poll::Ready(());
            }
            held.1 = Some(context.waker().clone());
            drop(held);
            timer.as_mut().poll(context)
        })
        .await;
    }
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_program_waits_and_hears_from_the_page_without_a_frame_that_nothing_asks() {
    let told: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (sender, receiver) = channel(4);
    let level = LiveValue::new(0.0);
    let (noted, shown) = (Rc::clone(&told), level.clone());
    let start = now();
    let mut page = Page::new(move |children| {
        let fetched = Signal::new("nothing yet");
        children.add("fetched", Element::label(move || fetched.get()), |_| {});
        children.add("level", Element::progress(shown), |_| {});
        spawn(async move {
            sleep(Duration::from_millis(60)).await;
            noted.borrow_mut().push("slept");
            while let Some(message) = receiver.recv().await {
                fetched.set(message);
                next_frame().await;
                noted.borrow_mut().push(message);
            }
            noted.borrow_mut().push("end");
        });
    });
    let count = |count| {
        let told = Rc::clone(&told);
        move || told.borrow().len() >= count
    };

    page.run_until(count(1)).await;
    assert_eq!(*told.borrow(), ["slept"]);
    assert!(now() - start >= Duration::from_millis(60));
    assert_eq!(page.frames, 1, "the first alone: the wait asked for none");
    assert!(page.wakes <= 3, "{} wakes for one wait", page.wakes);

    // What a page's callback does: it cannot wait.
    let sent = Cell::new(Some(sender));
    let answer = Closure::<dyn FnMut()>::new(move || {
        let sender = sent.take().expect("called once");
        sender.try_send("a song").expect("room");
        level.set(0.5);
    });
    set_timeout(answer.as_ref().unchecked_ref(), 20.0);
    page.run_until(count(3)).await;
    assert_eq!(*told.borrow(), ["slept", "a song", "end"]);
    assert!(page.frames <= 3, "{} frames for one message", page.frames);
    let kinds = ["main/fetched", "main/level"].map(|path| {
        let id = page.ui.element_by_path(path).expect("there");
        page.ui.element(id).expect("there").kind.clone()
    });
    assert_eq!(kinds[0], Kind::Label("a song".to_owned()));
    assert_eq!(kinds[1], Kind::Progress { share: Some(0.5) });
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_task_never_done_leaves_the_page_its_frames() {
    let taken = Rc::new(Cell::new(0_u64));
    let counted = Rc::clone(&taken);
    let mut page = Page::new(move |_| {
        let (sender, receiver) = channel(1 << 16);
        for message in 0..1_u32 << 16 {
            sender.try_send(message).expect("room");
        }
        spawn(async move {
            while let Some(message) = receiver.recv().await {
                // Each read is sent again: the channel is never empty.
                counted.set(counted.get() + 1);
                sender.try_send(message).expect("room");
            }
        });
        spawn(async {
            loop {
                next_frame().await;
            }
        });
    });
    let turns = Cell::new(0);
    page.run_until(|| turns.replace(turns.get() + 1) >= 10)
        .await;
    assert!(page.frames >= 5, "{} frames", page.frames);
    assert!(taken.get() > 0);
}
