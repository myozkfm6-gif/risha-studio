#!/usr/bin/env bash
# يبني مكتبة النواة لكل معمارية ويحطها بـ jniLibs
set -euo pipefail
cd "$(dirname "$0")/core"
NDK=${NDK:-${ANDROID_HOME:-/opt/android-sdk}/ndk/29.0.14206865}
BIN=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
for p in "${@:-arm64-v8a armeabi-v7a}"; do for abi in $p; do
  case $abi in
    arm64-v8a) t=aarch64-linux-android c=aarch64-linux-android26 ;;
    armeabi-v7a) t=armv7-linux-androideabi c=armv7a-linux-androideabi26 ;;
    x86_64) t=x86_64-linux-android c=x86_64-linux-android26 ;;
  esac
  v=$(echo $t | tr 'a-z-' 'A-Z_')
  env "CARGO_TARGET_${v}_LINKER=$BIN/$c-clang" cargo build --release --target $t
  out=${BUD_OUT:-../app/src/main/jniLibs}/$abi
  mkdir -p "$out"
  cp "${CARGO_TARGET_DIR:-target}/$t/release/libbud.so" "$out/"
done; done
