#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${ECKY_OCCT_RUNTIME_DIR:-$ROOT/.dist/runtime/occt}"
OCCT_ROOT="${ECKY_OCCT_SOURCE_ROOT:-}"
TBB_ROOT="${ECKY_TBB_SOURCE_ROOT:-}"

find_brew_formula() {
  local formula="$1" required_dir="$2" brew_root="" prefix
  if command -v brew >/dev/null && brew_root="$(brew --prefix "$formula" 2>/dev/null)"; then
    if [[ -n "$brew_root" && -d "$brew_root/$required_dir" && -d "$brew_root/lib" ]]; then
      printf '%s\n' "$brew_root"
      return
    fi
  fi
  for prefix in "/opt/homebrew/opt/$formula" "/usr/local/opt/$formula"; do
    if [[ -d "$prefix/$required_dir" && -d "$prefix/lib" ]]; then
      printf '%s\n' "$prefix"
      return
    fi
  done
}

if [[ -z "$OCCT_ROOT" ]]; then
  OCCT_ROOT="$(find_brew_formula opencascade include/opencascade)"
fi

if [[ -z "$OCCT_ROOT" || ! -d "$OCCT_ROOT/include/opencascade" || ! -d "$OCCT_ROOT/lib" ]]; then
  echo "OpenCascade SDK missing. Install it or set ECKY_OCCT_SOURCE_ROOT." >&2
  echo "Expected include/opencascade and lib under: ${OCCT_ROOT:-<empty>}" >&2
  exit 1
fi

if [[ -z "$TBB_ROOT" ]]; then
  TBB_ROOT="$(find_brew_formula tbb lib)"
fi

case "$(uname -s)" in
  Darwin)
    PLATFORM="macos"
    ABI_TAG="macos"
    LIB_EXT="dylib"
    ;;
  Linux)
    PLATFORM="linux"
    ABI_TAG="linux-gnu"
    LIB_EXT="so"
    ;;
  *)
    echo "Unsupported OCCT runtime packaging platform: $(uname -s)" >&2
    exit 1
    ;;
esac

ARCH="$(uname -m)"
case "$ARCH" in
  arm64|aarch64) ARCH="arm64" ;;
  x86_64|amd64) ARCH="x86_64" ;;
esac

REQUIRED_HEADERS=()
while IFS= read -r item; do
  REQUIRED_HEADERS+=("$item")
done < <(
  sed -n '/pub const REQUIRED_OCCT_HEADERS/,/];/p' \
    "$ROOT/src-tauri/src/ecky_cad_host/direct_occt_sdk.rs" \
    | sed -n 's/.*"\([^"]*\)".*/\1/p'
)
REQUIRED_LIBS=()
while IFS= read -r item; do
  REQUIRED_LIBS+=("$item")
done < <(
  sed -n '/pub const REQUIRED_OCCT_LIBS/,/];/p' \
    "$ROOT/src-tauri/src/ecky_cad_host/direct_occt_sdk.rs" \
    | sed -n 's/.*"\([^"]*\)".*/\1/p'
)

if [[ "${#REQUIRED_HEADERS[@]}" -eq 0 || "${#REQUIRED_LIBS[@]}" -eq 0 ]]; then
  echo "Could not read required OCCT headers/libs from direct_occt_sdk.rs" >&2
  exit 1
fi

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/include/opencascade" "$OUT_DIR/lib" "$OUT_DIR/licenses"
# Tauri copies resource files by value and does not walk symlinked directories.
# Materialize SDK aliases here so CLI and desktop packages have the same files.
rsync -aL --delete "$OCCT_ROOT/include/opencascade/" "$OUT_DIR/include/opencascade/"

copy_library_path() {
  local path="$1" dest
  dest="$OUT_DIR/lib/$(basename "$path")"
  if [[ ! -f "$dest" ]]; then
    cp -pL "$path" "$dest"
  fi
}

copy_lib_family() {
  local lib="$1"
  local found=0
  shopt -s nullglob
  for path in "$OCCT_ROOT/lib/lib${lib}"*."$LIB_EXT" "$OCCT_ROOT/lib/lib${lib}"*."$LIB_EXT".*; do
    [[ -f "$path" || -L "$path" ]] || continue
    copy_library_path "$path"
    found=1
  done
  shopt -u nullglob
  if [[ "$found" -eq 0 ]]; then
    echo "Missing required OCCT library family: lib${lib}*.${LIB_EXT}" >&2
    exit 1
  fi
}

for lib in "${REQUIRED_LIBS[@]}"; do
  copy_lib_family "$lib"
done

dylib_dependencies() {
  local listing
  listing="$(otool -L "$1")" || return 1
  # The second line is the library's install ID. Keep spaces in load paths.
  printf '%s\n' "$listing" | awk 'NR > 2 { sub(/^[[:space:]]+/, ""); sub(/ \(compatibility version.*$/, ""); print }'
}

if [[ "$PLATFORM" == "macos" ]]; then
  external_dependencies=""
  while :; do
    copied=0
    while IFS= read -r dylib; do
      dependencies="$(dylib_dependencies "$dylib")"
      while IFS= read -r dep; do
        [[ -z "$dep" || "$dep" == /usr/lib/* || "$dep" == /System/* ]] && continue
        dep_base="$(basename "$dep")"
        [[ -f "$OUT_DIR/lib/$dep_base" ]] && continue
        if [[ -f "$OCCT_ROOT/lib/$dep_base" ]]; then
          copy_library_path "$OCCT_ROOT/lib/$dep_base"
        elif [[ -n "$TBB_ROOT" && -f "$TBB_ROOT/lib/$dep_base" ]]; then
          copy_library_path "$TBB_ROOT/lib/$dep_base"
        elif [[ "$dep" == /* && -f "$dep" ]]; then
          # A locally installed SDK may still require other Homebrew formulas.
          if [[ "$external_dependencies" != *"$dep"$'\n'* ]]; then
            external_dependencies+="$dep"$'\n'
          fi
          continue
        else
          echo "Cannot relocate dependency $dep required by $dylib. Check the OCCT and TBB SDK paths." >&2
          exit 1
        fi
        copied=1
      done <<< "$dependencies"
    done < <(find "$OUT_DIR/lib" -type f -name "*.${LIB_EXT}")
    [[ "$copied" -eq 0 ]] && break
  done
  if [[ -n "$external_dependencies" ]]; then
    printf 'Warning: the selected OCCT SDK retains these external dependencies:\n%s' "$external_dependencies" >&2
  fi

  while IFS= read -r dylib; do
    base="$(basename "$dylib")"
    dependencies="$(dylib_dependencies "$dylib")"
    chmod u+w "$dylib"
    install_name_tool -id "@rpath/$base" "$dylib"
    while IFS= read -r dep; do
      [[ -z "$dep" || "$dep" == /usr/lib/* || "$dep" == /System/* ]] && continue
      dep_base="$(basename "$dep")"
      if [[ -f "$OUT_DIR/lib/$dep_base" && "$dep" != "@rpath/$dep_base" ]]; then
        install_name_tool -change "$dep" "@rpath/$dep_base" "$dylib"
      fi
    done <<< "$dependencies"
    codesign --force --sign - "$dylib"
  done < <(find "$OUT_DIR/lib" -type f -name "*.${LIB_EXT}")
fi

if [[ "$PLATFORM" == "linux" ]]; then
  # ldd resolves the complete dependency closure against the pinned SDK. Keep
  # system libc/libstdc++ external; bundle SDK and optional TBB dependencies.
  while :; do
    copied=0
    while IFS= read -r library; do
      while IFS= read -r dependency; do
        [[ -f "$OUT_DIR/lib/$(basename "$dependency")" ]] && continue
        if [[ "$dependency" == "$OCCT_ROOT/lib/"* || ( -n "$TBB_ROOT" && "$dependency" == "$TBB_ROOT/lib/"* ) ]]; then
          copy_library_path "$dependency"
          copied=1
        fi
      done < <(LD_LIBRARY_PATH="$OUT_DIR/lib:$OCCT_ROOT/lib${TBB_ROOT:+:$TBB_ROOT/lib}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ldd "$library" | awk '$2 == "=>" && $3 ~ /^\// {print $3}')
    done < <(find "$OUT_DIR/lib" -maxdepth 1 -type f -name '*.so*')
    [[ "$copied" -eq 0 ]] && break
  done
fi

for required in "${REQUIRED_HEADERS[@]}"; do
  if [[ ! -f "$OUT_DIR/include/opencascade/$required" ]]; then
    echo "Missing required OCCT header after copy: $required" >&2
    exit 1
  fi
done

for lib in "${REQUIRED_LIBS[@]}"; do
  if ! find "$OUT_DIR/lib" -maxdepth 1 -name "lib${lib}*.${LIB_EXT}" | grep -q .; then
    echo "Missing required OCCT library after copy: lib${lib}*.${LIB_EXT}" >&2
    exit 1
  fi
done

OCCT_VERSION="$(
  sed -n 's/^#define OCC_VERSION_COMPLETE "\(.*\)"/\1/p' \
    "$OUT_DIR/include/opencascade/Standard_Version.hxx" \
    | head -n 1
)"

copy_license() {
  local path="$1" name
  name="$(basename "$path")"
  if [[ ! -f "$OUT_DIR/licenses/$name" ]]; then
    cp -pL "$path" "$OUT_DIR/licenses/$name"
  fi
}

for name in LICENSE_LGPL_21.txt LICENSE_EXCEPTION.txt OCCT_LGPL_EXCEPTION.txt; do
  if [[ -f "$OCCT_ROOT/$name" ]]; then
    copy_license "$OCCT_ROOT/$name"
  fi
done
for license_dir in "$OCCT_ROOT/share" "$OCCT_ROOT/doc"; do
  [[ -d "$license_dir" ]] || continue
  while IFS= read -r path; do
    copy_license "$path"
  done < <(find -L "$license_dir" -type f \( -iname '*lgpl*.txt' -o -iname 'license_exception.txt' -o -iname '*occt*license*' \))
done

ECKY_OCCT_RUNTIME_DIR="$OUT_DIR" bash "$ROOT/scripts/build_direct_occt_runner.sh"
chmod -R u+rwX,go+rX "$OUT_DIR"

library_hashes="$(
  cd "$OUT_DIR/lib" && shasum -a 256 -- ./* \
    | jq -Rn '[inputs | capture("^(?<value>[0-9a-f]{64})  \\./(?<key>.+)$")] | from_entries'
)"
required_headers="$(jq -n '$ARGS.positional' --args "${REQUIRED_HEADERS[@]}")"
required_libraries="$(jq -n '$ARGS.positional' --args "${REQUIRED_LIBS[@]}")"
jq -n \
  --arg platform "$PLATFORM" --arg arch "$ARCH" --arg occtVersion "$OCCT_VERSION" --arg abiTag "$ABI_TAG" \
  --argjson requiredHeaders "$required_headers" --argjson requiredLibraries "$required_libraries" \
  --argjson libraryHashes "$library_hashes" \
  '{schemaVersion: "1", $platform, $arch, $occtVersion, $abiTag,
    includeDir: "include/opencascade", libDir: "lib", $requiredHeaders, $requiredLibraries, $libraryHashes}' \
  > "$OUT_DIR/manifest.json"

du -sh "$OUT_DIR"
echo "Prepared OCCT runtime: $OUT_DIR"
