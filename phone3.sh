R=target-android/aarch64-linux-android/release; D=/data/local/tmp/wct
adb push $R/with-wgpu $R/with-ash $D/ 2>&1 | tail -1
adb shell "cd $D; chmod 755 with-*
echo A default; ./with-wgpu; echo B PERF; PERF=1 ./with-wgpu; echo C belt; BELT=1 ./with-wgpu; echo D belt+PERF; BELT=1 PERF=1 ./with-wgpu; echo E vulkan; ./with-ash; echo F vulkan timeline; TL=1 ./with-ash" 2>&1
