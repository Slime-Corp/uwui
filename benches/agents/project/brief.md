You write a program on uwui, a UI framework in Rust, in the project of the current directory. uwui is new: what
you remember of other frameworks does not hold for it. Its source is in `../uwui`, for you to read: each crate in
`../uwui/crates` has its `README.md`, and its documentation is in its code.

`src/program.rs` holds the program. `Program` stays there, and starts from `Program::default()`. You may add files
to `src`; leave `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/look.rs` and the directory `look` as they are.
There is no network, and no other dependency to add. `cargo test` builds the program and runs its tests, without a
window.

What you write is judged by tests that you do not see. They open the program without a window, find each element by
its role, what a screen reader reads it as, and by its name, and use it as a person would. So every name and every
text that this brief quotes is to be exact, a text is to be an element of its own unless the brief says otherwise,
and what a person must see or press is to show in the window, of 900 by 640.

You are alone: nobody answers a question. Stop once the program does all that follows.

