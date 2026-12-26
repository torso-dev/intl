#!/bin/sh
# Prefills ICU4X's source cache for torso-format-datagen from GitHub, for networks where
# unicode.org and iana.org are unreachable (ICU4X's own downloader uses those hosts directly).
#
#   ./scripts/format-data-sources.sh ~/.cache/icu4x-source
#   ICU4X_SOURCE_CACHE=~/.cache/icu4x-source cargo run --release -p torso-format-datagen -- \
#     crates/torso-format/data/torso-format.postcard
#
# Versions must match what the datagen asks for: CLDR and ICU export from icu_provider_source's
# TESTED_* tags, tzdb from jiff-tzdb (torso_format::TZDB_VERSION), Unicode from TESTED_UNICODE_TAG.
set -eu
CACHE=${1:?usage: format-data-sources.sh <cache-dir>}
mkdir -p "$CACHE"
CACHE=$(cd "$CACHE" && pwd)
CLDR=49.0.0
ICUEXPORT=release-79.1rc
ICUEXPORT_FILE=icu4x-icuexportdata-79.1rc.zip
TZDB=2026f
UNICODE=18.0.0

fetch() { # url dest
  [ -s "$2" ] && return 0
  mkdir -p "$(dirname "$2")"
  curl -sSfL --retry 3 -o "$2.tmp" "$1" && mv "$2.tmp" "$2"
}

fetch "https://github.com/unicode-org/cldr-json/releases/download/$CLDR/cldr-$CLDR-json-full.zip" \
  "$CACHE/github.com/unicode-org/cldr-json/releases/download/$CLDR/cldr-$CLDR-json-full.zip"
fetch "https://github.com/unicode-org/icu/releases/download/$ICUEXPORT/$ICUEXPORT_FILE" \
  "$CACHE/github.com/unicode-org/icu/releases/download/$ICUEXPORT/$ICUEXPORT_FILE"

# tzdb: the same source files IANA's tarball holds, from the eggert/tz mirror, re-tarred.
TZ_TAR="$CACHE/www.iana.org/time-zones/repository/releases/tzdata$TZDB.tar.gz"
if [ ! -s "$TZ_TAR" ]; then
  TMP=$(mktemp -d)
  for f in africa antarctica asia australasia europe northamerica southamerica etcetera factory backward ziguard.awk; do
    fetch "https://raw.githubusercontent.com/eggert/tz/$TZDB/$f" "$TMP/$f"
  done
  mkdir -p "$(dirname "$TZ_TAR")"
  # Entries at the archive root ("africa", not "./africa"), as in IANA's tarball.
  (cd "$TMP" && tar czf "$TZ_TAR" africa antarctica asia australasia europe northamerica southamerica etcetera factory backward ziguard.awk)
  rm -rf "$TMP"
fi

# Unicode Character Database files the list and currency data need, from unicodetools.
UCD="$CACHE/www.unicode.org/Public/$UNICODE/ucd"
SRC="https://raw.githubusercontent.com/unicode-org/unicodetools/main/unicodetools/data/ucd/$UNICODE"
for f in Scripts.txt ScriptExtensions.txt PropertyAliases.txt PropertyValueAliases.txt \
  DerivedCoreProperties.txt DerivedNormalizationProps.txt PropList.txt UnicodeData.txt Blocks.txt \
  extracted/DerivedGeneralCategory.txt emoji/emoji-data.txt; do
  fetch "$SRC/$f" "$UCD/$f"
done
echo "ICU4X source cache ready: $CACHE"
