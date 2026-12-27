# What wgpu costs

A trial of 2026-12-27, thrown away: the same image drawn by wgpu and by Vulkan alone. Its figures are in
`docs/measurements.md` of `main`, "wgpu beside Vulkan alone".

```sh
cargo build --release --bin with-wgpu --features with-wgpu
cargo build --release --bin with-ash --features with-ash
```

Each program takes `start` (the start alone), `image <file>` (the pixels, to compare), or nothing: the start, then
600 frames at 120 a second and 1,500 without a pause. `LOW=1` takes the integrated GPU. For with-wgpu, `PERF=1`
takes its other hint of memory, `BELT=1` its staging belt, `WAITMAX=1` waits for the GPU without a limit. For
with-ash, `TL=1` waits on a timeline semaphore, as wgpu does. `pc2.sh`, `android.sh` and `phone3.sh` are the
last runs; `results.md` holds the raw output of all of them.
