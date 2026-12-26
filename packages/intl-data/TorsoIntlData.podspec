require 'json'

package = JSON.parse(File.read(File.join(__dir__, 'package.json')))

Pod::Spec.new do |s|
  s.name           = 'TorsoIntlData'
  s.version        = package['version']
  s.summary        = package['description']
  s.description    = package['description']
  s.license        = package['license']
  s.author         = package['author']
  s.homepage       = package['homepage']
  s.platforms      = { :ios => min_ios_version_supported }
  s.source         = { git: 'https://github.com/torso-dev/intl.git', tag: "v#{s.version}" }

  # `RCTTorsoIntlData.mm` is the Turbo Module (codegen spec `NativeTorsoIntlDataSpec`, from
  # src/NativeTorsoIntlData.ts): it says where the pack is.
  s.source_files = 'ios/*.mm'
  # The pack, once, in its own resource bundle (TorsoIntlData.bundle), which the module finds
  # whether the pod is a static library or a framework. `pnpm build` copies it into assets/.
  s.resource_bundles = { 'TorsoIntlData' => ['assets/torso-intl-data/torso-format.postcard'] }

  # React Native's dependencies for a Turbo Module, codegen output included.
  install_modules_dependencies(s)
end
