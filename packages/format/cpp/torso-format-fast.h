// Torso Format's JSI fast path: see torso-format-fast.cpp. Hand-written; the `Format` TurboModule
// (ios/Format.mm, android/cpp-adapter.cpp) calls install() from installFastPath().
#pragma once

#include <jsi/jsi.h>

namespace torso_format_fast {
// Defines `globalThis.__torsoFormatFast`: one host function per hot call (numberFormat,
// numberFormatDecimal, dateTimeFormat, pluralRulesSelect, relativeTimeFormat, displayNamesOf,
// listFormat, collatorCompare), each taking the uniffi handle first.
void install(facebook::jsi::Runtime &runtime);
} // namespace torso_format_fast
