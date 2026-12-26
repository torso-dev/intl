// The `Format` TurboModule: installs Torso Format's JSI fast path (cpp/torso-format-fast.cpp) as
// `globalThis.__torsoFormatFast`. The Rust core itself runs through @ubjs/react-native's player.
import type { TurboModule } from "react-native";
import { TurboModuleRegistry } from "react-native";

export interface Spec extends TurboModule {
  installFastPath(): boolean;
}

// Its Rust library ships in the same pod, so without the module there's no engine either. That
// happens when the app lists a package that uses Torso Format (Torso Intl, say) but not
// Torso Format itself: autolinking builds native code only for the packages an app lists.
function load(): Spec {
  const module = TurboModuleRegistry.get<Spec>("Format");
  if (module == null) {
    throw new Error(
      "Torso Format: its native module (Format) isn't in the app. Add @torso/format and " +
        "@torso/intl-data to the app's own dependencies, run pod install and rebuild the app " +
        "(React Native builds native code only for the packages the app itself lists).",
    );
  }
  return module;
}

export default load();
