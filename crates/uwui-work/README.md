# uwui-work

Heavy work for a program on uwui, done on the threads that the program chooses, its result awaited by a
[task](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/tasks.md) of its interface:

```rust,ignore
let workers = Workers::new(|job| { std::thread::spawn(job); });
spawn(async move {
    match workers.run(|| decode(file)).await {
        Ok(image) => shown.set(Some(image)),
        Err(Lost) => failed.set(true),
    }
});
```

## Role

- `Workers` holds the one thing that differs from a program to another, a function that has a job run: on a thread of its own, in a
  pool of the program's, in an engine's.
- `Workers::run` gives it the work at once, and a future of the result. A task cancelled drops that future: work that has not begun
  then never does.
- Work that panics, or that the program's threads dropped, gives `Lost`: the task that waits is never left waiting.

## Entry points

`Workers`, `Job`, `Running`, `Lost`: all in `src/lib.rs`.

## Tests

`src/lib.rs`'s own, on threads, and one with an interface, whose task awaits a job.

## Dependencies

None but the standard library; `uwui` for its tests alone. Its future runs in any executor.

## Must not

- Start a thread or choose how many: the program does, by the function that it gives.
- Know a library's pool: tokio's adapter, if a program asks one, is a crate of its own.
