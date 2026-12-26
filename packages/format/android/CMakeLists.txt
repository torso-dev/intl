# The `Format` TurboModule's native half: the JSI fast path (../cpp/torso-format-fast.cpp), which
# calls the Rust core's fast entry points (crates/torso-format-ffi/src/fast.rs) directly.
cmake_minimum_required(VERSION 3.13)
project(TorsoFormat)

set(CMAKE_CXX_STANDARD 20)

add_library(torso-format SHARED
  ../cpp/torso-format-fast.cpp
  cpp-adapter.cpp
)
target_include_directories(torso-format PRIVATE ../cpp)
target_compile_options(torso-format PRIVATE -O2 -fexceptions -frtti -Wall -Werror)
# 16 KB pages (required for Android 15+).
target_link_options(torso-format PRIVATE "-Wl,-z,max-page-size=16384")

find_package(ReactAndroid REQUIRED CONFIG)
find_library(LOGCAT log)

# The Rust core, `pnpm build:android`'s libtorso_format_ffi.so for this ABI. Linked by name from
# its directory, so the DT_NEEDED entry is the bare file name the app ships it under: the same
# library @ubjs/react-native's player opens, loaded once.
target_link_directories(torso-format PRIVATE ${CMAKE_SOURCE_DIR}/src/main/jniLibs/${ANDROID_ABI})

target_link_libraries(torso-format
  ReactAndroid::jsi
  ReactAndroid::reactnative
  ${LOGCAT}
  torso_format_ffi
)
