# Raw output, 2026-12-27

Tabs made spaces, `ms` and `us` as printed. `submit` is the elapsed time to record and submit, `cpu` the whole
process's, the wait and its repeats included. The scripts beside are the last ones: the runs below were typed by hand
where a script does not hold them.

## RX 9070 XT

```
wgpu    open_ms=43.6 first_ms=44.8 start_cpu_ms=43.3 paced_submit_us=336 paced_submit_p99=523 paced_cpu_us=291 fast_submit_us=37 fast_frame_us=176 fast_cpu_us=54 pss_mb=41.0 rss_mb=51.9 anon_mb=9.0
vulkan  open_ms=40.9 first_ms=41.8 start_cpu_ms=39.7 paced_submit_us=195 paced_submit_p99=1084 paced_cpu_us=227 fast_submit_us=32 fast_frame_us=170 fast_cpu_us=40 pss_mb=35.8 rss_mb=46.6 anon_mb=7.5
wgpu    open_ms=57.5 first_ms=58.6 start_cpu_ms=57.2 paced_submit_us=166 paced_submit_p99=1027 paced_cpu_us=275 fast_submit_us=59 fast_frame_us=209 fast_cpu_us=69 pss_mb=41.0 rss_mb=51.9 anon_mb=9.0
vulkan  open_ms=65.0 first_ms=66.8 start_cpu_ms=55.4 paced_submit_us=113 paced_submit_p99=490 paced_cpu_us=195 fast_submit_us=20 fast_frame_us=120 fast_cpu_us=30 pss_mb=36.2 rss_mb=46.6 anon_mb=7.5
wgpu    open_ms=45.1 first_ms=46.6 start_cpu_ms=45.7 paced_submit_us=103 paced_submit_p99=483 paced_cpu_us=195 fast_submit_us=35 fast_frame_us=166 fast_cpu_us=50 pss_mb=41.4 rss_mb=51.9 anon_mb=9.0
vulkan  open_ms=40.8 first_ms=41.5 start_cpu_ms=38.2 paced_submit_us=158 paced_submit_p99=401 paced_cpu_us=195 fast_submit_us=19 fast_frame_us=121 fast_cpu_us=29 pss_mb=36.2 rss_mb=46.6 anon_mb=7.5
vulkan  open_ms=63.1 first_ms=66.6 start_cpu_ms=46.8 paced_submit_us=261 paced_submit_p99=557 paced_cpu_us=221 fast_submit_us=20 fast_frame_us=144 fast_cpu_us=33 pss_mb=35.8 rss_mb=46.6 anon_mb=7.5   (an earlier run)
PERF=1
wgpu    open_ms=43.4 first_ms=44.7 start_cpu_ms=44.1 paced_submit_us=330 paced_submit_p99=474 paced_cpu_us=271 fast_submit_us=36 fast_frame_us=171 fast_cpu_us=52 pss_mb=41.4 rss_mb=51.9 anon_mb=9.0
first_ms of 12 starts, sorted
wgpu    41.2 41.8 42.4 42.8 43.0 43.2 44.0 44.1 44.4 44.8 45.7 47.7
vulkan  35.4 36.4 37.8 37.8 38.1 38.5 38.6 38.8 39.1 39.7 39.8 41.8
images, both GPUs: 0 bytes differ, 789,592 pixels drawn
```

## The 7800X3D's integrated GPU (LOW=1)

```
wgpu    open_ms=60.4 first_ms=63.1 paced_submit_us=95 paced_cpu_us=152 fast_submit_us=53 fast_frame_us=924 fast_cpu_us=74 rss_mb=51.7
vulkan  open_ms=37.9 first_ms=39.0 paced_submit_us=55 paced_cpu_us=82 fast_submit_us=37 fast_frame_us=913 fast_cpu_us=47 rss_mb=46.6
wgpu    open_ms=50.8 first_ms=53.6 paced_submit_us=99 paced_cpu_us=147 fast_submit_us=47 fast_frame_us=916 fast_cpu_us=71 rss_mb=51.7
vulkan  open_ms=39.0 first_ms=40.3 paced_submit_us=45 paced_cpu_us=64 fast_submit_us=27 fast_frame_us=887 fast_cpu_us=45 rss_mb=46.6
```

## Pixel 10, PowerVR D-Series DXT-48-1536 MC1

```
images: cmp says the same, 0 bytes differ
wgpu    first_ms=209.2 paced_submit_us=4598 paced_submit_p99=7432 paced_cpu_us=6382 fast_submit_us=3453 fast_frame_us=5603 fast_cpu_us=4944 pss_mb=44.9 rss_mb=54.8 anon_mb=21.8   early timeouts 116812
vulkan  first_ms=177.7 paced_submit_us=1673 paced_submit_p99=3941 paced_cpu_us=1656 fast_submit_us=673 fast_frame_us=2437 fast_cpu_us=951 pss_mb=33.7 rss_mb=43.7 anon_mb=13.9
wgpu    first_ms=260.8 paced_submit_us=4708 paced_submit_p99=6818 paced_cpu_us=6623 fast_submit_us=4050 fast_frame_us=6272 fast_cpu_us=5741 pss_mb=44.8 rss_mb=54.7 anon_mb=21.7   early timeouts 101297
vulkan  first_ms=177.0 paced_submit_us=1661 paced_submit_p99=2828 paced_cpu_us=1635 fast_submit_us=667 fast_frame_us=2416 fast_cpu_us=962 pss_mb=33.8 rss_mb=43.7 anon_mb=13.8
wgpu    first_ms=214.3 paced_submit_us=4484 paced_submit_p99=6533 paced_cpu_us=6341 fast_submit_us=3611 fast_frame_us=5784 fast_cpu_us=5438   early 110544, write, record, finish, submit = 326, 62, 1850, 1659 us
wgpu PERF=1          paced_submit_us=4414 fast_submit_us=3868   331, 64, 1892, 1696
wgpu BELT=1          paced_submit_us=4026 fast_submit_us=3294   0, 91, 1903, 1507
wgpu BELT=1 PERF=1   paced_submit_us=4320 fast_submit_us=3661   0, 104, 2112, 1667
vulkan  first_ms=166.8 paced_submit_us=1662 paced_submit_p99=2560 paced_cpu_us=1656 fast_submit_us=672 fast_frame_us=2419 fast_cpu_us=982 rss_mb=43.5
vulkan TL=1          paced_submit_us=1775 paced_cpu_us=1942 fast_submit_us=835 fast_cpu_us=1296   early 0
first_ms of 8 starts, in turn
wgpu    229.2 226.1 213.2 250.6 224.1 266.4 264.1 198.4
vulkan  163.3 164.2 174.6 170.5 174.3 171.2 169.1 167.6
a wait of the processor's on a timeline semaphore, signalled 2 ms later by a thread, 200 times: 0 ended early, without a limit or with 5 s
wgpu asked to wait without a limit, before the program asked again: `Timeout` stopped 9 of 14 runs: the image, the 3 runs, 5 starts of 10
Vulkan's 3 runs beside them: paced_submit_us=1646 1642 1635 fast_submit_us=672 672 662
```
