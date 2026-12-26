// The codegen spec of the `TorsoIntlData` Turbo Module (`codegenConfig` in package.json):
// `ios/RCTTorsoIntlData.mm` and `android/.../TorsoIntlDataModule.kt` implement it.
import { TurboModuleRegistry, type TurboModule } from "react-native";

export interface Spec extends TurboModule {
  /**
   * Where the data pack is: `length` bytes of the file at `path` from `offset`. Synchronous, as
   * the engines read it on first use. Throws if the app doesn't contain it. On Android, an app
   * that compresses the asset gets a one-time copy in its files (about 19 MB, written once per
   * install or update): `androidResources { noCompress += "postcard" }` avoids it.
   */
  getPackFile(): { path: string; offset: number; length: number };
}

/**
 * The native module. A function rather than the usual default export so that importing the
 * package (on the web, or in tests) doesn't throw; codegen finds the call wherever it is.
 *
 * Throws, naming the fix, when the app wasn't built with it: autolinking builds native code only
 * for the packages an app lists itself, so an app that lists Torso Format (or Search, or
 * Recurrence) but not this package has this JavaScript and no pack.
 */
export function getNativeTorsoIntlData(): Spec {
  const module = TurboModuleRegistry.get<Spec>("TorsoIntlData");
  if (module == null) {
    throw new Error(
      "Torso Intl Data: the data pack's native module (TorsoIntlData) isn't in the app. Add " +
        "@torso/intl-data to the app's own dependencies, run pod install and rebuild the app " +
        "(React Native builds native code only for the packages the app itself lists).",
    );
  }
  return module;
}
