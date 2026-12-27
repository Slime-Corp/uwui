set -e
T=$(ls -d $ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$T/aarch64-linux-android34-clang CARGO_TARGET_DIR=$PWD/target-android CARGO_BUILD_JOBS=8
for p in wgpu ash; do cargo build -q --release --target aarch64-linux-android --bin with-$p --features with-$p; done
ls -l target-android/aarch64-linux-android/release/with-wgpu target-android/aarch64-linux-android/release/with-ash
