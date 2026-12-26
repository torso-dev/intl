# Torso Format on iOS: the `Format` TurboModule (ios/, Objective-C++, and the JSI fast path in
# cpp/), written by hand, and the Rust core as a dynamic framework, which @ubjs/react-native's JSI
# player opens by name and the fast path links.
require "json"

package = JSON.parse(File.read(File.join(__dir__, "package.json")))

Pod::Spec.new do |s|
  s.name         = "Format"
  s.version      = package["version"]
  s.summary      = package["description"]
  s.homepage     = package["homepage"]
  s.license      = package["license"]
  s.authors      = package["author"]

  s.platforms    = { :ios => min_ios_version_supported }
  s.source       = { :git => "https://github.com/torso-dev/intl.git", :tag => "#{s.version}" }

  # The spec's generated code ships with the package (codegenConfig.includesGeneratedCode).
  s.source_files = "ios/**/*.{h,m,mm}", "cpp/**/*.{h,cpp}"

  # torso-format-ffi as a dynamic framework (`pnpm build:ios`): CocoaPods embeds, signs and links it,
  # so the fast path resolves its entry points. The player dlopens
  # <app>/Frameworks/torso_format_ffi.framework/torso_format_ffi (the library name in
  # src/generated), so the framework, and the xcframework it is named after, keep that name.
  s.vendored_frameworks = "ios/torso_format_ffi.xcframework"
  # The player runs the Rust core. A missing pod here is the earliest sign that @ubjs/react-native
  # is not a direct dependency of the app.
  s.dependency "UbjsReactNative"

  install_modules_dependencies(s)
end
