// Torso Format's JSI fast path for the hot calls: NumberFormat.format (numbers and decimal strings),
// DateTimeFormat.format, PluralRules.select, RelativeTimeFormat.format, DisplayNames.of,
// ListFormat.format and Collator.compare. Through the generated uniffi binding each is several JSI
// calls (clone the handle, a buffer per string argument, the call, read the returned buffer, free
// it) and several JavaScript allocations; here each is one: Rust takes the arguments as they are
// and writes the text into a stack buffer (crates/torso-format-ffi/src/fast.rs), and it comes back
// as a JavaScript value. Each returns `undefined` for anything it doesn't handle (an error, text
// longer than the buffer), and the wrapper (src/core.ts) then calls the uniffi method, which throws
// the proper error.
#include "torso-format-fast.h"

#include <cstddef>
#include <cstdint>
#include <functional>
#include <string>
#include <utility>

namespace jsi = facebook::jsi;

extern "C" {
int64_t torso_format_fast_number_format(uint64_t handle, double value, uint8_t *out, size_t cap);
int64_t torso_format_fast_number_format_decimal(uint64_t handle, const uint8_t *value,
                                                size_t value_len, uint8_t *out, size_t cap);
int64_t torso_format_fast_date_time_format(uint64_t handle, double epoch_ms, uint8_t *out,
                                           size_t cap);
int64_t torso_format_fast_plural_rules_select(uint64_t handle, double value, uint8_t *out,
                                              size_t cap);
int64_t torso_format_fast_relative_time_format(uint64_t handle, double value, const uint8_t *unit,
                                               size_t unit_len, uint8_t *out, size_t cap);
int64_t torso_format_fast_display_names_of(uint64_t handle, const uint8_t *code, size_t code_len,
                                           uint8_t *out, size_t cap);
int64_t torso_format_fast_list_format(uint64_t handle, const uint8_t *items, size_t items_len,
                                      uint8_t *out, size_t cap);
int32_t torso_format_fast_collator_compare(uint64_t handle, const uint8_t *x, size_t x_len,
                                           const uint8_t *y, size_t y_len);
}

namespace torso_format_fast {
namespace {

// Long enough for any number, date or short list Format writes; longer text takes the uniffi path.
constexpr size_t kBuffer = 1024;
// fast.rs's NONE: the answer is "none" (DisplayNames.of with no name).
constexpr int64_t kNone = -2;

using Host = std::function<jsi::Value(jsi::Runtime &, const jsi::Value *, size_t)>;

jsi::Function function(jsi::Runtime &runtime, const char *name, unsigned params, Host body) {
  return jsi::Function::createFromHostFunction(
      runtime, jsi::PropNameID::forAscii(runtime, name), params,
      [body = std::move(body)](jsi::Runtime &rt, const jsi::Value &, const jsi::Value *args,
                               size_t count) -> jsi::Value { return body(rt, args, count); });
}

// The uniffi object's handle, as the generated binding holds it: a BigInt.
bool handle(jsi::Runtime &rt, const jsi::Value &v, uint64_t &out) {
  if (!v.isBigInt()) return false;
  out = v.getBigInt(rt).getUint64(rt);
  return true;
}

// What an entry returned: the text in `buffer`, null for none, or undefined (not handled here).
jsi::Value result(jsi::Runtime &rt, int64_t length, const uint8_t *buffer) {
  if (length == kNone) return jsi::Value::null();
  if (length < 0) return jsi::Value::undefined();
  return jsi::String::createFromUtf8(rt, buffer, static_cast<size_t>(length));
}

const uint8_t *bytes(const std::string &s) { return reinterpret_cast<const uint8_t *>(s.data()); }

// (handle, number) → text
using NumberEntry = int64_t (*)(uint64_t, double, uint8_t *, size_t);
jsi::Function numberEntry(jsi::Runtime &runtime, const char *name, NumberEntry fn) {
  return function(runtime, name, 2, [fn](jsi::Runtime &rt, const jsi::Value *args, size_t count) {
    uint64_t h;
    if (count < 2 || !handle(rt, args[0], h) || !args[1].isNumber()) return jsi::Value::undefined();
    uint8_t buffer[kBuffer];
    return result(rt, fn(h, args[1].getNumber(), buffer, kBuffer), buffer);
  });
}

// (handle, string) → text
using StringEntry = int64_t (*)(uint64_t, const uint8_t *, size_t, uint8_t *, size_t);
jsi::Function stringEntry(jsi::Runtime &runtime, const char *name, StringEntry fn) {
  return function(runtime, name, 2, [fn](jsi::Runtime &rt, const jsi::Value *args, size_t count) {
    uint64_t h;
    if (count < 2 || !handle(rt, args[0], h) || !args[1].isString()) return jsi::Value::undefined();
    std::string arg = args[1].getString(rt).utf8(rt);
    uint8_t buffer[kBuffer];
    return result(rt, fn(h, bytes(arg), arg.size(), buffer, kBuffer), buffer);
  });
}

} // namespace

void install(jsi::Runtime &runtime) {
  jsi::Object fast(runtime);
  fast.setProperty(runtime, "numberFormat",
                   numberEntry(runtime, "numberFormat", torso_format_fast_number_format));
  fast.setProperty(runtime, "numberFormatDecimal",
                   stringEntry(runtime, "numberFormatDecimal",
                               torso_format_fast_number_format_decimal));
  fast.setProperty(runtime, "dateTimeFormat",
                   numberEntry(runtime, "dateTimeFormat", torso_format_fast_date_time_format));
  fast.setProperty(runtime, "pluralRulesSelect",
                   numberEntry(runtime, "pluralRulesSelect", torso_format_fast_plural_rules_select));
  fast.setProperty(runtime, "displayNamesOf",
                   stringEntry(runtime, "displayNamesOf", torso_format_fast_display_names_of));

  // (handle, number, unit) → text
  fast.setProperty(
      runtime, "relativeTimeFormat",
      function(runtime, "relativeTimeFormat", 3,
               [](jsi::Runtime &rt, const jsi::Value *args, size_t count) -> jsi::Value {
                 uint64_t h;
                 if (count < 3 || !handle(rt, args[0], h) || !args[1].isNumber() ||
                     !args[2].isString())
                   return jsi::Value::undefined();
                 std::string unit = args[2].getString(rt).utf8(rt);
                 uint8_t buffer[kBuffer];
                 return result(rt,
                               torso_format_fast_relative_time_format(
                                   h, args[1].getNumber(), bytes(unit), unit.size(), buffer,
                                   kBuffer),
                               buffer);
               }));

  // (handle, string[]) → text. The items go to Rust as one buffer: each a 4-byte little-endian
  // length, then its UTF-8.
  fast.setProperty(
      runtime, "listFormat",
      function(runtime, "listFormat", 2,
               [](jsi::Runtime &rt, const jsi::Value *args, size_t count) -> jsi::Value {
                 uint64_t h;
                 if (count < 2 || !handle(rt, args[0], h) || !args[1].isObject())
                   return jsi::Value::undefined();
                 jsi::Object list = args[1].getObject(rt);
                 if (!list.isArray(rt)) return jsi::Value::undefined();
                 jsi::Array items = list.getArray(rt);
                 std::string packed;
                 size_t n = items.size(rt);
                 for (size_t i = 0; i < n; i++) {
                   jsi::Value item = items.getValueAtIndex(rt, i);
                   if (!item.isString()) return jsi::Value::undefined();
                   std::string s = item.getString(rt).utf8(rt);
                   uint32_t len = static_cast<uint32_t>(s.size());
                   for (int b = 0; b < 4; b++) packed.push_back(static_cast<char>((len >> (8 * b)) & 0xff));
                   packed += s;
                 }
                 uint8_t buffer[kBuffer];
                 return result(rt,
                               torso_format_fast_list_format(h, bytes(packed), packed.size(),
                                                             buffer, kBuffer),
                               buffer);
               }));

  // (handle, x, y) → -1, 0 or 1
  fast.setProperty(
      runtime, "collatorCompare",
      function(runtime, "collatorCompare", 3,
               [](jsi::Runtime &rt, const jsi::Value *args, size_t count) -> jsi::Value {
                 uint64_t h;
                 if (count < 3 || !handle(rt, args[0], h) || !args[1].isString() ||
                     !args[2].isString())
                   return jsi::Value::undefined();
                 std::string x = args[1].getString(rt).utf8(rt);
                 std::string y = args[2].getString(rt).utf8(rt);
                 int32_t order =
                     torso_format_fast_collator_compare(h, bytes(x), x.size(), bytes(y), y.size());
                 if (order < -1 || order > 1) return jsi::Value::undefined();
                 return jsi::Value(order);
               }));

  runtime.global().setProperty(runtime, "__torsoFormatFast", fast);
}

} // namespace torso_format_fast
