// No header: `codegenConfig.ios.modulesProvider` in package.json finds this class by name.
#import <TorsoIntlDataSpec/TorsoIntlDataSpec.h>

/// The `TorsoIntlData` Turbo Module: where the data pack is (`packFile()` in src/index.native.ts).
@interface RCTTorsoIntlData : NSObject <NativeTorsoIntlDataSpec>
@end

@implementation RCTTorsoIntlData

RCT_EXPORT_MODULE(TorsoIntlData)

+ (BOOL)requiresMainQueueSetup
{
  return NO;
}

- (std::shared_ptr<facebook::react::TurboModule>)getTurboModule:
    (const facebook::react::ObjCTurboModule::InitParams &)params
{
  return std::make_shared<facebook::react::NativeTorsoIntlDataSpecJSI>(params);
}

/// The pack in TorsoIntlData.bundle (the podspec's resource bundle), the whole file. Looked up
/// once; synchronous, on the JS thread, since it only reads a directory entry.
- (NSDictionary *)getPackFile
{
  static NSDictionary *pack;
  static NSString *failure;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    NSBundle *owner = [NSBundle bundleForClass:[RCTTorsoIntlData class]];
    NSURL *bundleURL = [owner URLForResource:@"TorsoIntlData" withExtension:@"bundle"];
    NSBundle *resources = bundleURL != nil ? [NSBundle bundleWithURL:bundleURL] : nil;
    NSString *path = [resources pathForResource:@"torso-format" ofType:@"postcard"];
    if (path == nil) {
      failure = @"TorsoIntlData.bundle/torso-format.postcard isn't in the app: run `pod install` "
                @"after installing @torso/intl-data";
      return;
    }
    NSError *error = nil;
    NSDictionary<NSFileAttributeKey, id> *attributes =
        [[NSFileManager defaultManager] attributesOfItemAtPath:path error:&error];
    unsigned long long size = attributes != nil ? [attributes fileSize] : 0;
    if (size == 0) {
      failure = [NSString stringWithFormat:@"can't read the data pack at %@: %@", path,
                                           error.localizedDescription ?: @"it is empty"];
      return;
    }
    pack = @{@"path" : path, @"offset" : @0, @"length" : @(size)};
  });
  if (pack == nil) {
    @throw [NSException exceptionWithName:NSInternalInconsistencyException
                                   reason:[@"Torso Intl Data: " stringByAppendingString:failure]
                                 userInfo:nil];
  }
  return pack;
}

@end
