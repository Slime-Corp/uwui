# Live values, tasks and other threads

Concerns: `crates/uwui/src/tasks.rs`, `crates/uwui/src/tasks`, `crates/uwui/src/live.rs`, `crates/uwui/src/signals/graph/tasks.rs`, `crates/uwui/src/tree/live/tasks.rs`, `crates/uwui/src/tree/live/values.rs`, `crates/uwui-work`

What an application does over time, and how other threads take part, beside [signals](state.md). The tests named are in `crates/uwui/tests/tasks.rs`, unless said otherwise.

## Threads

- **The interface runs on its host's thread,** and a `Ui` and its signals stay on the thread that made them, for good: the contrary could not be promised after the 1.0. The compiler refuses to send one.
- **Other threads hold a channel's sender or a live value, never a signal.** A task of the view receives, and sets the signals.
- **The interface's thread never waits for them:** a task that receives only tries a channel's lock, one that sends holds one for a few instructions, and `send_blocking` panics there with its fix. uwui starts no thread for tasks nor timers. On the web, where the page's callbacks take the other threads' place,
  a program changes nothing but that it uses `try_send`. Checked in Chromium by `crates/uwui/tests/web.rs`.

## Tasks

- **`spawn` starts a task that its scope owns,** and gives nothing back: the view, the element of a handler, the effect that ran it. Once that scope goes, the task is cancelled and what it holds dropped, as in SwiftUI and Floem; GPUI and Rune bind it to a value that the code keeps,
  which it may forget. A task started by another belongs to its parent's scope. Checked by `a_task_goes_with_the_element_that_started_it_and_what_it_holds_is_dropped`.
- **They run after the input, before the frame, or at a *wake*,** which draws nothing: the tasks run, then the closures that read what they changed. A frame follows only where that shows in a window that someone sees. A hidden window runs its tasks and never draws for them. Checked by
  `a_timer_that_changes_nothing_shown_asks_for_no_frame` and, in a compositor, `a_hidden_windows_tasks_run_without_a_frame`.
- **No task holds the interface.** They take turns in *rounds*, each polled once a round at most: a frame begins one, and without frames one begins 4 ms after the last at the soonest. Woken again, or started by a task, it waits for the next. A round lasts 2 ms, half a frame at 240 Hz,
  shared among the tasks that wait; those left go first in the next. A sender faster than the interface slows the frames, never stops them. A share is of time, not a number of messages: heavy ones would overrun a frame. Checked by
  `a_sender_without_end_slows_the_frames_and_never_stops_them` and `tasks_share_the_time_of_a_frame_and_those_left_go_first_in_the_next`.
- **A task and a message carry who caused them,** an agent or another, [as signals do](causes.md). A task that receives messages for several handles each apart by
  `Receiver::each`, or it stays an agent's after the first of an agent's. Checked by `a_message_handled_apart_leaves_its_task_as_trusted_as_before`, in `crates/uwui/tests/causes.rs`.
- **One poll is the program's:** uwui cannot cut it short. A long computation goes to another thread.
- **What a task waits of the time,** and the time of day, are on [a page of their own](clock.md).
- **The program's own waker, `Ui::waker`, is told from those of the tasks:** alone it may have a hidden window [drawn](frames.md), as for an agent's request. Checked by `a_wake_of_the_programs_own_is_told_from_those_of_the_tasks`.
- **Heavy work runs where the application chooses:** tokio, a pool of its own, a thread; its result comes back through a channel. `uwui-work` does so in one call, on threads that the application gives, apart from the core so that neither depends on the other.

## Channels

- **There are two kinds.** `channel` keeps each message, up to a number that the program gives: `try_send` gives the message back when it is full, `send` waits for room without holding a thread, `send_blocking` holds its own. `latest` keeps the last value alone.
  Refused: a channel without a bound, which piles up in memory while a window is hidden.
- **A burst wakes the host once,** is received in one turn, and the closures that read what it changed run once, after it. Fifteen streams of which one shows build no view for the others. Checked by `fifteen_streams_of_which_one_shows_build_no_view_for_the_others`.
- **A channel ends by itself:** `recv` gives `None` once every sender is gone, `send` fails with `Closed` once the receiver is. One task receives at a time: a second would take the first's wakes.
- **What a message means is the program's:** a batch, a part, a key that names the signal to change.

## Live values

- **What moves at each frame is a *live value*,** `LiveValue`: a number below the signals, that any thread writes without waiting for the interface; the first written after a frame wakes the host. It keeps the last; or the highest since it was last drawn, so that a meter misses no peak, but in the slower of two windows that share one.
- **An element reads it as its window draws,** once a frame, whoever asks. A change asks for a frame, of the window that shows it alone, and draws that element again: no code of the application's runs, nothing is styled nor laid out. `Element::progress` alone takes one today.
  Checked by `a_live_value_draws_its_element_alone_and_runs_nothing`.

## What they cost

On a busy Ryzen 7 7800X3D (2026-12-31), medians: a wake beside 1,000 tasks that wait, 0.1 µs; the wake that reads 10,000 messages, 421 µs; a number sent by another thread, in the display list 62 µs later; the frame after a live value changed, 1 µs, 8 allocations. A task that waits holds 243
bytes; one that sleeps once, then ends, takes 3 allocations. CI counts them, by the benchmark [`ui.tasks`](../../benches/README.md).

## Not built yet

- **A live value that keeps a short history,** for a drawing of a sound: with the first element that draws one, a [widget that a program writes](widgets.md).
- **tokio's adapter,** at [Stage 4](stages.md), with Pluto. Until then a program sends its results by a channel. Another library's channel works in a task, but knows nothing of its share: a program that reads one bounds what it takes itself.

## See also

- [Signals](state.md)
- [Code and files reloaded in development](reload.md): what a reload keeps of tasks and channels
- [The time that a program reads](clock.md): a task's timer, `next_frame`, a clock on screen
- [Panics and crash reports](crashes.md)
