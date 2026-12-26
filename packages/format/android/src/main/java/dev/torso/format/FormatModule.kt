package dev.torso.format

import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.module.annotations.ReactModule

/**
 * The `Format` TurboModule: installs Torso Format's JSI fast path (cpp/torso-format-fast.cpp,
 * through cpp-adapter.cpp). The Rust core itself runs through @ubjs/react-native's player.
 */
@ReactModule(name = FormatModule.NAME)
class FormatModule(reactContext: ReactApplicationContext) : NativeFormatSpec(reactContext) {
  override fun getName(): String = NAME

  // Runs on the JS thread (a synchronous method), as installing into the runtime must.
  override fun installFastPath(): Boolean {
    val runtime = reactApplicationContext.javaScriptContextHolder?.get() ?: return false
    if (runtime == 0L) {
      return false
    }
    nativeInstallFastPath(runtime)
    return true
  }

  companion object {
    const val NAME = "Format"

    @JvmStatic private external fun nativeInstallFastPath(runtimePointer: Long)

    init {
      // Its DT_NEEDED entry loads libtorso_format_ffi.so first: the library the player opens too.
      System.loadLibrary("torso-format")
    }
  }
}
