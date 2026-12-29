# Signals, live values, tasks and other threads

Concerns: `crates/uwui`

How an application's state changes its interface, how a value that moves at each frame reaches the screen, what runs the interface's asynchronous tasks, and how other threads take part.

- **Any thread may wake the host, by its waker** (`Ui::waker`), which the [host](host-api.md), what runs the interface, gives and the tree hands out. It only asks for a step: it carries nothing and runs nothing.
  Checked by `the_hosts_waker_wakes_the_host_from_any_thread`.
- **The interface runs on its host's thread.** No type nor test holds it yet.

## Not built yet

All of it comes with uwui's [Stage 1](stages.md), but tokio's adapter. Until then, a program [describes its interface again](tree.md) as its state changes, and runs its tasks itself.

### Signals

- **State changes the interface through signals.** A *signal* is a value that knows what reads it. A view's function runs once. A closure given where a value would be, a text, a class, a selection, changes that part of
  its element alone when a signal that it read changes. Where the elements themselves depend on a signal, the program adds [a child made again](tree.md), `Children::live`.
- **Each signal, handler and task belongs to a *scope*,** what made it: the view, a list's row, a part made again. `Children::once` makes them one time for each place where a widget is shown, and drops them with its
  element. A list disposes of the rows that leave, and a scope disposed cancels what it started: nothing is to be cleaned by hand.
- **An *effect* is a closure that runs again as its signals change.** The signals and the handlers that it made go when it runs again.
- **The tree holds the graph of its signals.** One that a widget reads by its own `get`, within a call of the tree's, is written down too: its change makes that call again, and no other. One of another tree's is an error.
- **A widget's state is lent through a handle that notices the first write:** nobody declares a change, since a declaration forgotten leaves an old image without a word.
- **A signal whose scope is gone:** `get` panics, and names where the signal was made and where it was read. `try_get` gives none: the call for a task that may outlive its view. A late write is dropped, with a message.
- **What a view keeps has a name that its author gives,** found by what is shown, as a thread's, not by a place in the tree. Two words tell two things: kept for a [reload](reload.md), and kept
  on disk with the window's state, at Stage 4. The same view shown twice names each.
- **Stage 1 also settles** a list fed by its changes, by key, at their cost and not the list's. uwui builds its own signals, one of [the parts that it writes](independence.md).

### Live values

- **What moves at each frame is a *live value*:** a cell of the tree, below the signals, that any thread writes without a lock. It keeps its latest value; or the highest since it was last read, so that a meter misses no
  peak; or a short history.
- **An element reads it as it is drawn,** once a frame, whoever asks. A change asks for a frame, and draws that element alone again: no code of the application's runs, nothing is styled, laid out or allocated.

### Tasks

- **`spawn` starts a task on the interface's thread;** its future need not be `Send`. The scope that runs the call owns it: once that scope is disposed, the task is cancelled and its future dropped, with what it holds. A
  task started by another belongs to its parent's scope. An application closed drops the tasks that still wait.
- **The *executor* runs them within a frame, after its input, or at a *wake*,** which draws nothing: the tasks run, then the closures that read what they changed; styles, layout and drawing wait for a frame. It outlives
  a [reload](reload.md), and the waker of a task that a reload cancelled wakes no other.
- **A task woken outside a frame asks for a wake, not a frame,** as by another thread's message. The wake asks for a frame when what changed shows in a tree on screen. A hidden window runs its tasks and never draws for them.
- **No task holds the interface.** Each is polled once a frame at most, after the closures that the view's own changes touched. Woken again in that frame, it waits for the next one and asks for it. One poll takes messages for a share of the frame's time, then waits for the next frame: a sender faster than the interface slows the frames, never stops them.
- **`sleep` waits on its [clock](time.md),** the host's, or its root's at the root's speed; tests simulate it. uwui starts no thread for its timers: the host waits for the next one, and forgets one dropped with its task.

- **Heavy work runs where the application chooses:** tokio, a pool of its own, a thread. Its result comes back through a channel. uwui gives a neutral adapter for it, apart from the core,
  and tokio's at Stage 4.

### Other threads

- **They hold a channel's sender, never a signal:** uwui's channel, or tokio's. A task of the view receives, and sets the signals. A burst sent between two frames is received in the next one, and the closures that read
  what it changed run once, after it. Without a bound, what is sent while a window is hidden would pile up in memory.
- **The interface's thread never waits for them.** Its `Receiver` reads without waiting, and `recv` ends with `None` once every sender is gone. One task receives at a time: a second would take the first's wakes. A
  `Sender` can be cloned and sent to any thread; `send` fails with `Closed` once the receiver is gone.
- **There are two kinds of channel.** One keeps each message, up to a number that the program gives: `try_send` gives the message back when it is full, and `send` waits for room without holding a
  thread. The other keeps the last value alone. A browser's callback cannot wait: it uses `try_send`, and says what it does when the channel is full. The size of a message is the program's.
- **A task takes messages for a share of the frame's time,** not a number of them: heavy ones would overrun a frame.
- **On the web, nothing changes for a program:** the senders are on the page's own thread, and time comes from the host.
- **What a message means is the program's:** a batch, a part, a key that names the signal to change.
- **A `Ui` stays on the thread that made it,** for good: the contrary could not be promised after the 1.0.

## See also

- [Code and files reloaded in development](reload.md): what a reload keeps of signals, tasks and channels
- [The time that motion reads](time.md): when a task's timer ends, `next_frame`, a clock on screen
- [Errors, panics and crash reports](errors.md)
