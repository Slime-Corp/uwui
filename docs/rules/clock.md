# The time that a program reads

Concerns: `crates/uwui/src/clock.rs`, `crates/uwui/src/tasks/timers.rs`, `crates/uwui-windowing/src/time_of_day.rs`

What [a task](tasks.md) waits for, and what the code of a program asks of the time: `uwui::tasks` and `uwui::clock`. Which clock each part of the interface follows is on [the page of motion's time](time.md).

## Timers and readings

The tests named are in `crates/uwui/tests/tasks.rs`.

- **A task's timer, `sleep`, ends when its clock reaches its deadline,** the host's, or its root's at the root's speed: what is left of it stands still while that root is paused.
  It counts from its first await, and lets the frame under way go by, so that a task that waits for no time never holds the interface.
  Checked by `a_timer_follows_the_clock_of_its_root_paused_slowed_and_set_back`.
- **The host wakes for it without a frame,** in a hidden window too: it waits for `Ui::next_wake`, beside `Ui::next_frame_due`, which is for what waits only to change the
  drawing. A host promises only the first wake that its platform allows. One forgotten with its task asks for none.
  Checked by `a_timer_ends_at_a_wake_that_the_host_was_asked_for_and_draws_nothing_itself`.
- **The present time is the clock's,** where the host gives one, never the time given for a frame, which is when it will show: read as the present, it would end a timer up to two
  refreshes early. Checked by `a_frame_that_shows_later_moves_neither_the_present_time_nor_a_timer` and
  `a_frame_that_shows_later_ends_no_timer_of_a_roots_clock_early`.
- **Three readings:** `now()`, the host's present time; `Ui::shown_at`, when the window of an element shows its frame; `next_frame()`, awaited by a task that must run at each frame, and
  given when that frame shows. None is a signal: code would run at each frame of a motion.
  ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md))
- **The time of day comes from the host,** `TimeOfDay`: the time in UTC, the zone's name and its offset. A clock on screen follows `time_of_day`, by the second or the minute, one wait for all that read
  it. It is read again from the system at each tick and as the system resumes, never counted, so that a clock set or a zone changed mends itself at the next one. It rests while its
  window does not show. Formats and the rules of zones are not the host's. Checked by `a_clock_on_screen_runs_again_as_each_minute_starts_and_not_before`.
  ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md))

## Not built yet

- **A clock or a zone that the system says it changed** is read at the next tick alone, a minute late at most: no host listens for it. Nor does the host give the offset's next change, which a
  program that plans over days would read; none does.
  ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md))

## See also

- [The time that motion reads](time.md)
- [Live values, tasks and other threads](tasks.md)
- [The host's API](host-api.md): the clocks that a host gives
