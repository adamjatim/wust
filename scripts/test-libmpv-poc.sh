#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  bash scripts/test-libmpv-poc.sh --libmpv PATH --media PATH [--media PATH ...] [--runtime-seconds N]

Options:
  --libmpv PATH          Full path to libmpv-2.dll
  --media PATH           Media file to test (repeatable; at least one required)
  --runtime-seconds N    Runtime limit per file (1-3600, default: 15)
  -h, --help             Show this help
USAGE
}

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

library_path=""
runtime_seconds=15
media_paths=()

while (($#)); do
  case "$1" in
    --libmpv)
      (($# >= 2)) || die "--libmpv requires a path"
      library_path="$2"
      shift 2
      ;;
    --media)
      (($# >= 2)) || die "--media requires a path"
      media_paths+=("$2")
      shift 2
      ;;
    --runtime-seconds)
      (($# >= 2)) || die "--runtime-seconds requires a value"
      runtime_seconds="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "unknown argument: $1 (see --help)"
      ;;
  esac
done

[[ -n "$library_path" ]] || die "--libmpv is required"
(("${#media_paths[@]}" > 0)) || die "at least one --media path is required"
[[ "$runtime_seconds" =~ ^[0-9]+$ ]] || die "--runtime-seconds must be an integer"
((runtime_seconds >= 1 && runtime_seconds <= 3600)) || die "--runtime-seconds must be between 1 and 3600"
command -v cargo >/dev/null 2>&1 || die "cargo was not found; install Rust with rustup"
[[ -f "$library_path" ]] || die "libmpv DLL does not exist: $library_path"

# Convert Git Bash/MSYS paths to native Windows paths before passing them to
# the Windows executable. cygpath is supplied by Git for Windows.
library_path_for_hash="$library_path"
library_directory="$(dirname "$library_path")"
if command -v cygpath >/dev/null 2>&1; then
  library_path="$(cygpath -aw "$library_path")"
fi

export WUST_LIBMPV_PATH="$library_path"
export PATH="$library_directory:$PATH"

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    die "sha256sum or shasum is required to record reproducible test hashes"
  fi
}

printf 'libmpv path : %s\n' "$WUST_LIBMPV_PATH"
printf 'libmpv SHA256: %s\n' "$(sha256_file "$library_path_for_hash")"
printf 'Runtime     : %s seconds per media file\n\n' "$runtime_seconds"

for media_path in "${media_paths[@]}"; do
  [[ -f "$media_path" ]] || die "media file does not exist: $media_path"
  media_native="$media_path"
  if command -v cygpath >/dev/null 2>&1; then
    media_native="$(cygpath -aw "$media_path")"
  fi

  printf '%s\n' '============================================================'
  printf 'Media       : %s\n' "$media_native"
  printf 'Media SHA256: %s\n' "$(sha256_file "$media_path")"
  printf '%s\n' '============================================================'

  cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release -- \
    "$media_native" --runtime-seconds "$runtime_seconds"
done

printf '\nAll supplied media files passed the libmpv load smoke test.\n'
