package dev.torso.intldata

import com.facebook.react.BaseReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.module.model.ReactModuleInfo
import com.facebook.react.module.model.ReactModuleInfoProvider

/** Autolinked into the app's `PackageList`: provides the `TorsoIntlData` Turbo Module. */
class TorsoIntlDataPackage : BaseReactPackage() {
  override fun getModule(name: String, reactContext: ReactApplicationContext): NativeModule? =
      if (name == TorsoIntlDataModule.NAME) TorsoIntlDataModule(reactContext) else null

  override fun getReactModuleInfoProvider(): ReactModuleInfoProvider = ReactModuleInfoProvider {
    mapOf(
        TorsoIntlDataModule.NAME to
            ReactModuleInfo(
                name = TorsoIntlDataModule.NAME,
                className = TorsoIntlDataModule::class.java.name,
                canOverrideExistingModule = false,
                needsEagerInit = false,
                isCxxModule = false,
                isTurboModule = true,
            ),
    )
  }
}
