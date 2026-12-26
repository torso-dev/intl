// The `Format` TurboModule on iOS. installFastPath needs the JS runtime, which an Objective-C method
// isn't given, so the module's JSI class maps it to a C++ host function that is.
#import "Format.h"

#include "torso-format-fast.h"

#ifdef RCT_NEW_ARCH_ENABLED
namespace torso_format_module {
using namespace facebook::react;

class JSI_EXPORT FormatSpecJSI : public ObjCTurboModule {
public:
  explicit FormatSpecJSI(const ObjCTurboModule::InitParams &params) : ObjCTurboModule(params) {
    methodMap_["installFastPath"] = MethodMetadata{0, installFastPath};
  }

private:
  static facebook::jsi::Value installFastPath(facebook::jsi::Runtime &rt, TurboModule &,
                                              const facebook::jsi::Value *, size_t) {
    torso_format_fast::install(rt);
    return facebook::jsi::Value(true);
  }
};
} // namespace torso_format_module
#endif

@implementation Format
RCT_EXPORT_MODULE()

#ifdef RCT_NEW_ARCH_ENABLED
- (NSNumber *)installFastPath {
  // FormatSpecJSI answers this method itself, with the runtime.
  @throw [NSException exceptionWithName:@"UnreachableException"
                                 reason:@"installFastPath runs in FormatSpecJSI"
                               userInfo:nil];
}

- (std::shared_ptr<facebook::react::TurboModule>)getTurboModule:
    (const facebook::react::ObjCTurboModule::InitParams &)params {
  return std::make_shared<torso_format_module::FormatSpecJSI>(params);
}
#endif

@end
