// The `Format` TurboModule: installs the JSI fast path (cpp/torso-format-fast.cpp).
#ifdef RCT_NEW_ARCH_ENABLED
#import "NativeTorsoFormatSpec.h"

@interface Format : NSObject <NativeFormatSpec>
#else
#import <React/RCTBridgeModule.h>

@interface Format : NSObject <RCTBridgeModule>
#endif

@end
