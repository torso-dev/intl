// The `Format` TurboModule's native half on Android: FormatModule.installFastPath() hands over
// the JS runtime, and this installs the JSI fast path (cpp/torso-format-fast.cpp) into it.
#include <jni.h>
#include <jsi/jsi.h>

#include "torso-format-fast.h"

extern "C" JNIEXPORT void JNICALL Java_dev_torso_format_FormatModule_nativeInstallFastPath(
    JNIEnv *, jclass, jlong runtimePointer) {
  auto *runtime = reinterpret_cast<facebook::jsi::Runtime *>(runtimePointer);
  torso_format_fast::install(*runtime);
}
