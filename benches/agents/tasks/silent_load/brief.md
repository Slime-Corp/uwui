# The songs that come only once the pointer moves

`src/program.rs` holds a library of songs, read from a slow disk. A person reports:

> I press `Load` and it says `Loading…`, for as long as I wait. As soon as I move the pointer, the songs are there.

Find the cause and mend it. `read_songs` stands for the disk: leave it as it is. The window still never waits for it:
`Loading…` shows at once. The program has no other fault to look for, and all else that it does stays as it is.
