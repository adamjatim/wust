#!/usr/bin/env bash
set -euo pipefail

# Unified installer and environment checker for Wust (Linux & Windows/Git Bash).
# Default mode downloads a prebuilt binary from GitHub Releases and verifies its
# SHA-256 checksum before installing (never silently compiles from source).
# On Linux, detects all installed desktop sessions and sets up non-colliding
# login restore autostart without modifying user dotfiles.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

MODE="install"
CHANNEL="stable"
REPO="adamjatim/wust"
FROM_BINARY=""
FROM_SOURCE=0
NO_AUTOSTART=0

usage() {
    cat <<'EOF'
Usage: scripts/install.sh [OPTIONS]

Options:
  --check                 Audit OS, installed sessions, and runtime tools (no changes)
  --channel <name>        Release channel for prebuilt download: stable (default) or canary
  --repo <owner/repo>     GitHub repository for releases (default: adamjatim/wust)
  --from-binary <path>    Install an already-built wust-app binary
  --from-source           Compile locally with Cargo instead of downloading a prebuilt binary
  --no-autostart          Skip XDG autostart / systemd --user unit installation
  --uninstall             Remove installed binary, launcher, and autostart entries
                          (preserves user wallpaper library)
  -h, --help              Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --check)
            MODE="check"
            shift
            ;;
        --channel)
            if [[ $# -lt 2 ]]; then
                echo "error: --channel requires 'stable' or 'canary'" >&2
                exit 1
            fi
            CHANNEL="$2"
            if [[ "${CHANNEL}" != "stable" && "${CHANNEL}" != "canary" ]]; then
                echo "error: unsupported channel '${CHANNEL}' (use 'stable' or 'canary')" >&2
                exit 1
            fi
            shift 2
            ;;
        --repo)
            if [[ $# -lt 2 ]]; then
                echo "error: --repo requires owner/repo" >&2
                exit 1
            fi
            REPO="$2"
            shift 2
            ;;
        --from-binary)
            if [[ $# -lt 2 ]]; then
                echo "error: --from-binary requires a file path" >&2
                exit 1
            fi
            FROM_BINARY="$2"
            shift 2
            ;;
        --from-source)
            FROM_SOURCE=1
            shift
            ;;
        --no-autostart)
            NO_AUTOSTART=1
            shift
            ;;
        --uninstall)
            MODE="uninstall"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

has_cmd() {
    command -v "$1" >/dev/null 2>&1
}

path_contains() {
    local dir="$1"
    case ":${PATH}:" in
        *":${dir}:"*) return 0 ;;
        *) return 1 ;;
    esac
}

detect_os() {
    local uname_s
    uname_s="$(uname -s 2>/dev/null || echo unknown)"
    case "${uname_s}" in
        Linux) echo "linux" ;;
        MINGW*|MSYS*|CYGWIN*) echo "windows" ;;
        *)
            if [[ "${OS:-}" == "Windows_NT" ]]; then
                echo "windows"
            else
                echo "unsupported:${uname_s}"
            fi
            ;;
    esac
}

detect_arch() {
    local raw
    raw="$(uname -m 2>/dev/null || echo unknown)"
    case "${raw}" in
        x86_64|amd64|AMD64) echo "x86_64" ;;
        aarch64|arm64|ARM64) echo "aarch64" ;;
        *) echo "unsupported:${raw}" ;;
    esac
}

verify_sha256() {
    local checksum_file="$1"
    local archive_name="$2"
    local expected actual

    expected="$(awk -v name="${archive_name}" '$2 == name || $2 == "*" name {print $1; exit}' "${checksum_file}")"
    if [[ -z "${expected}" ]]; then
        echo "error: SHA256SUMS.txt does not contain an entry for ${archive_name}" >&2
        return 1
    fi

    if has_cmd sha256sum; then
        actual="$(sha256sum "${archive_name}" | awk '{print $1}')"
    elif has_cmd shasum; then
        actual="$(shasum -a 256 "${archive_name}" | awk '{print $1}')"
    elif has_cmd powershell.exe; then
        actual="$(powershell.exe -NoProfile -Command "(Get-FileHash -Algorithm SHA256 '${archive_name}').Hash.ToLower()" | tr -d '\r')"
    else
        echo "error: no SHA-256 verification tool found (sha256sum, shasum, or PowerShell)" >&2
        return 1
    fi

    if [[ "${actual}" != "${expected}" ]]; then
        echo "error: SHA-256 verification failed for ${archive_name}" >&2
        echo "  expected: ${expected}" >&2
        echo "  actual:   ${actual}" >&2
        return 1
    fi
    echo "Verified SHA-256 checksum for ${archive_name}."
}

download_prebuilt() {
    local os="$1"
    local arch="$2"
    local dest_bin="$3"

    local ext="tar.gz"
    local bin_name="wust-app"
    if [[ "${os}" == "windows" ]]; then
        ext="zip"
        bin_name="wust-app.exe"
    fi

    local asset_name="wust-app-${os}-${arch}.${ext}"
    if ! has_cmd curl; then
        echo "error: curl is required to download prebuilt binaries (or use --from-binary / --from-source)" >&2
        exit 1
    fi

    local api_url
    if [[ "${CHANNEL}" == "stable" ]]; then
        api_url="https://api.github.com/repos/${REPO}/releases/latest"
    else
        api_url="https://api.github.com/repos/${REPO}/releases?per_page=20"
    fi

    local tmp_dir
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "${tmp_dir}"' RETURN

    local meta_file="${tmp_dir}/release.json"
    if ! curl -fsSL -H "Accept: application/vnd.github+json" "${api_url}" -o "${meta_file}"; then
        echo "error: no ${CHANNEL} release found at https://github.com/${REPO}/releases" >&2
        echo "hint: pass --from-binary <path> or --from-source to install locally." >&2
        exit 1
    fi

    local urls
    if has_cmd python3; then
        urls="$(python3 - "${meta_file}" "${CHANNEL}" "${asset_name}" <<'PY'
import json, sys
data = json.load(open(sys.argv[1]))
channel, asset_name = sys.argv[2], sys.argv[3]
release = None
if channel == "stable":
    release = data if isinstance(data, dict) else None
else:
    if isinstance(data, list):
        for r in data:
            if not r.get("draft") and r.get("prerelease"):
                release = r
                break
if not release:
    sys.exit(2)
tag = release.get("tag_name", "unknown")
assets = {a["name"]: a["browser_download_url"] for a in release.get("assets", [])}
if asset_name not in assets or "SHA256SUMS.txt" not in assets:
    sys.exit(3)
print(f"{tag}|{assets[asset_name]}|{assets['SHA256SUMS.txt']}")
PY
)" || {
            echo "error: no matching ${CHANNEL} prebuilt asset (${asset_name}) with SHA256SUMS.txt found in ${REPO}." >&2
            echo "hint: pass --from-binary <path> or --from-source to install locally." >&2
            exit 1
        }
    elif has_cmd jq; then
        local selector
        if [[ "${CHANNEL}" == "stable" ]]; then
            selector='.'
        else
            selector='map(select((.draft | not) and .prerelease)) | first'
        fi
        urls="$(jq -r --arg name "${asset_name}" "
            (${selector}) as \$r |
            if \$r == null then empty else
              (\$r.assets | map({key: .name, value: .browser_download_url}) | from_entries) as \$a |
              if \$a[\$name] and \$a[\"SHA256SUMS.txt\"] then
                \"\(\$r.tag_name)|\(\$a[\$name])|\(\$a[\"SHA256SUMS.txt\"])\"
              else empty end
            end" "${meta_file}")"
        if [[ -z "${urls}" ]]; then
            echo "error: no matching ${CHANNEL} prebuilt asset (${asset_name}) with SHA256SUMS.txt found in ${REPO}." >&2
            echo "hint: pass --from-binary <path> or --from-source to install locally." >&2
            exit 1
        fi
    else
        echo "error: python3 or jq is required to resolve GitHub release assets (or use --from-binary / --from-source)" >&2
        exit 1
    fi

    local tag asset_url sums_url
    IFS='|' read -r tag asset_url sums_url <<<"${urls}"
    echo "Downloading ${asset_name} (${tag}) from ${REPO}..."

    curl -fsSL "${asset_url}" -o "${tmp_dir}/${asset_name}"
    curl -fsSL "${sums_url}" -o "${tmp_dir}/SHA256SUMS.txt"

    (cd "${tmp_dir}" && verify_sha256 "SHA256SUMS.txt" "${asset_name}")

    mkdir -p "${tmp_dir}/extract"
    if [[ "${ext}" == "tar.gz" ]]; then
        tar -xzf "${tmp_dir}/${asset_name}" -C "${tmp_dir}/extract"
        install -m 0755 "${tmp_dir}/extract/${bin_name}" "${dest_bin}"
    else
        if has_cmd unzip; then
            unzip -q -o "${tmp_dir}/${asset_name}" -d "${tmp_dir}/extract"
        elif has_cmd powershell.exe; then
            powershell.exe -NoProfile -Command "Expand-Archive -Path '${tmp_dir}/${asset_name}' -DestinationPath '${tmp_dir}/extract' -Force"
        else
            echo "error: unzip or PowerShell is required to extract ${asset_name}" >&2
            exit 1
        fi
        cp -f "${tmp_dir}/extract/${bin_name}" "${dest_bin}"
    fi
}

run_windows() {
    local install_dir="${LOCALAPPDATA:-}/Wust/bin"
    local target_exe="${install_dir}/wust-app.exe"
    local arch
    arch="$(detect_arch)"

    echo "=== System ==="
    local win_caption="unknown"
    local win_display_ver="unknown"
    local win_build="0"
    local win_ubr="0"
    if has_cmd powershell.exe; then
        local ps_out
        ps_out="$(powershell.exe -NoProfile -Command "\$p = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'; \"\$(\$p.ProductName)|\$(\$p.DisplayVersion)|\$(\$p.CurrentBuildNumber)|\$(\$p.UBR)\"" 2>/dev/null | tr -d '\r' || true)"
        if [[ -n "${ps_out}" ]]; then
            IFS='|' read -r win_caption win_display_ver win_build win_ubr <<<"${ps_out}"
        fi
    elif has_cmd cmd; then
        win_caption="$(cmd //c ver 2>/dev/null | tr -d '\r' || echo unknown)"
    fi

    echo "OS:       ${win_caption} (${win_display_ver}, build ${win_build}.${win_ubr})"
    echo "Arch:     ${arch}"
    echo ""
    echo "=== Support Status ==="
    echo "  [ok]   Static wallpaper (Windows 10/11)"
    if [[ "${win_build}" =~ ^[0-9]+$ ]] && (( win_build < 26100 )); then
        echo "  [warn] Live wallpaper virtual-desktop routing requires Windows 11 build 26100.2605+ (detected ${win_build}.${win_ubr})."
    fi
    if [[ -f "${REPO_ROOT}/vendor/libmpv/windows-x86_64/bin/libmpv-2.dll" ]] || [[ -n "${WUST_LIBMPV_PATH:-}" ]]; then
        echo "  [warn] Live wallpaper is experimental (libmpv detected)."
    else
        echo "  [warn] Live wallpaper is experimental (libmpv-2.dll not configured; static wallpaper only)."
    fi

    if [[ "${MODE}" == "check" ]]; then
        return 0
    fi

    if [[ "${MODE}" == "uninstall" ]]; then
        if [[ -f "${target_exe}" ]]; then
            rm -f "${target_exe}"
            echo "Removed ${target_exe}"
        else
            echo "Not installed: ${target_exe}"
        fi
        return 0
    fi

    if [[ -z "${LOCALAPPDATA:-}" ]]; then
        echo "error: LOCALAPPDATA is not set" >&2
        exit 1
    fi
    if [[ "${arch}" == unsupported:* ]]; then
        echo "error: unsupported architecture: ${arch#unsupported:}" >&2
        exit 1
    fi

    mkdir -p "${install_dir}"
    if [[ -n "${FROM_BINARY}" ]]; then
        if [[ ! -f "${FROM_BINARY}" ]]; then
            echo "error: binary not found: ${FROM_BINARY}" >&2
            exit 1
        fi
        cp -f "${FROM_BINARY}" "${target_exe}"
    elif [[ "${FROM_SOURCE}" -eq 1 ]]; then
        echo "Building wust-app (release, Windows)..."
        (cd "${REPO_ROOT}" && cargo build --release -p wust-app --bin wust-app)
        cp -f "${REPO_ROOT}/target/release/wust-app.exe" "${target_exe}"
    else
        download_prebuilt "windows" "${arch}" "${target_exe}"
    fi
    echo "Installed: ${target_exe}"
    echo "Note: add ${install_dir} to your Windows user PATH to run wust-app directly."
}

FOUND_UWSM=0
FOUND_XDG_DES=()
FOUND_MANUAL_WMS=()

add_unique() {
    local -n arr_ref="$1"
    local val="$2"
    local item
    for item in "${arr_ref[@]:-}"; do
        [[ "${item}" == "${val}" ]] && return 0
    done
    arr_ref+=("${val}")
}

audit_linux_sessions() {
    local desktop_files=()
    local dir file
    for dir in /usr/share/wayland-sessions /usr/share/xsessions /usr/local/share/wayland-sessions /usr/local/share/xsessions; do
        [[ -d "${dir}" ]] || continue
        for file in "${dir}"/*.desktop; do
            [[ -f "${file}" ]] || continue
            desktop_files+=("${file}")
        done
    done

    echo ""
    echo "=== Detected Desktop Sessions ==="
    if [[ ${#desktop_files[@]} -eq 0 ]]; then
        echo "  [warn] No desktop session files found in /usr/share/{wayland-sessions,xsessions}."
        return 0
    fi

    local base kind lower_base seen_key
    local seen_sessions=()
    for file in "${desktop_files[@]}"; do
        base="$(basename "${file}" .desktop)"
        lower_base="$(echo "${base}" | tr '[:upper:]' '[:lower:]')"
        if [[ "${file}" == *"/wayland-sessions/"* ]]; then
            kind="wayland"
        else
            kind="x11"
        fi
        seen_key="${kind}:${lower_base}"
        local already_seen=0 s
        for s in "${seen_sessions[@]:-}"; do
            if [[ "${s}" == "${seen_key}" ]]; then
                already_seen=1
                break
            fi
        done
        if [[ "${already_seen}" -eq 1 ]]; then
            continue
        fi
        seen_sessions+=("${seen_key}")

        case "${lower_base}" in
            *hyprland*uwsm*)
                FOUND_UWSM=1
                if has_cmd hyprctl && has_cmd hyprpaper; then
                    echo "  [ok]   ${base} (${kind}) — ready (hyprpaper; login restore via systemd)"
                elif has_cmd awww || has_cmd swww; then
                    echo "  [ok]   ${base} (${kind}) — ready ($(has_cmd awww && echo awww || echo swww) fallback; login restore via systemd)"
                else
                    echo "  [warn] ${base} (${kind}) — install hyprpaper or awww to apply wallpapers"
                fi
                ;;
            *hyprland*)
                add_unique FOUND_MANUAL_WMS "hyprland: add 'exec-once = wust-app --restore' to hyprland.conf"
                if has_cmd hyprctl && has_cmd hyprpaper; then
                    echo "  [warn] ${base} (${kind}) — experimental (hyprpaper found; add exec-once manually)"
                elif has_cmd awww || has_cmd swww; then
                    echo "  [warn] ${base} (${kind}) — experimental ($(has_cmd awww && echo awww || echo swww) found; add exec-once manually)"
                else
                    echo "  [warn] ${base} (${kind}) — install hyprpaper or awww; add exec-once manually"
                fi
                ;;
            *plasma*|*kde*)
                add_unique FOUND_XDG_DES "KDE"
                if [[ "${kind}" == "wayland" ]]; then
                    if has_cmd plasma-apply-wallpaperimage; then
                        echo "  [ok]   ${base} (${kind}) — ready (plasma-apply-wallpaperimage$(has_cmd kscreen-doctor && echo ', kscreen-doctor' || echo ''); login restore via XDG autostart)"
                    elif has_cmd qdbus6 || has_cmd qdbus; then
                        echo "  [ok]   ${base} (${kind}) — ready (qdbus fallback; login restore via XDG autostart)"
                    else
                        echo "  [warn] ${base} (${kind}) — install plasma-apply-wallpaperimage or qdbus6"
                    fi
                else
                    if has_cmd plasma-apply-wallpaperimage || has_cmd qdbus6 || has_cmd qdbus; then
                        echo "  [warn] ${base} (${kind}) — experimental (X11 Plasma not yet verified; login restore via XDG autostart)"
                    else
                        echo "  [warn] ${base} (${kind}) — experimental; install plasma-apply-wallpaperimage or qdbus6"
                    fi
                fi
                ;;
            *gnome*)
                add_unique FOUND_XDG_DES "GNOME"
                if has_cmd gsettings; then
                    echo "  [warn] ${base} (${kind}) — experimental (gsettings found$(has_cmd gdctl && echo ', gdctl' || echo ''); login restore via XDG autostart)"
                else
                    echo "  [warn] ${base} (${kind}) — experimental; install gsettings (glib2/dconf)"
                fi
                ;;
            *xfce*)
                add_unique FOUND_XDG_DES "XFCE"
                echo "  [warn] ${base} (${kind}) — experimental (uses X11 fallback: xwallpaper/feh)"
                ;;
            *sway*|*niri*|*river*|*labwc*|*wayfire*)
                if [[ "${lower_base}" == *uwsm* ]]; then
                    FOUND_UWSM=1
                else
                    add_unique FOUND_MANUAL_WMS "${base}: run 'wust-app --restore' at session startup"
                fi
                if has_cmd awww || has_cmd swww; then
                    echo "  [warn] ${base} (${kind}) — experimental ($(has_cmd awww && echo awww || echo swww) found)"
                else
                    echo "  [warn] ${base} (${kind}) — experimental; install awww (formerly swww) and run awww-daemon"
                fi
                ;;
            *i3*|*bspwm*|*dwm*|*openbox*|*awesome*|*herbstluftwm*|*qtile*)
                add_unique FOUND_MANUAL_WMS "${base}: run 'wust-app --restore' at session startup"
                if has_cmd xwallpaper || has_cmd feh; then
                    echo "  [warn] ${base} (${kind}) — experimental ($(has_cmd xwallpaper && echo xwallpaper || echo feh) found)"
                else
                    echo "  [warn] ${base} (${kind}) — experimental; install xwallpaper or feh"
                fi
                ;;
            *)
                echo "  [warn] ${base} (${kind}) — unsupported/experimental (will try Wayland or X11 fallback)"
                ;;
        esac
    done
}

run_linux() {
    local bin_dir="${XDG_BIN_HOME:-${HOME}/.local/bin}"
    local target_bin="${bin_dir}/wust-app"
    local data_dir="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local config_dir="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local app_desktop="${data_dir}/applications/wust.desktop"
    local autostart_desktop="${config_dir}/autostart/wust-restore.desktop"
    local systemd_unit="${config_dir}/systemd/user/wust-restore.service"
    local arch
    arch="$(detect_arch)"

    local distro_pretty="unknown"
    if [[ -r /etc/os-release ]]; then
        # shellcheck disable=SC1091
        source /etc/os-release
        distro_pretty="${PRETTY_NAME:-${ID:-unknown}}"
    fi

    echo "=== System ==="
    echo "Distro:   ${distro_pretty}"
    echo "Kernel:   $(uname -r 2>/dev/null || echo unknown) (${arch})"
    echo "Session:  ${XDG_CURRENT_DESKTOP:-unknown} (${XDG_SESSION_TYPE:-unknown}, ${DESKTOP_SESSION:-unknown})"

    if grep -qiE 'microsoft|wsl' /proc/version 2>/dev/null; then
        echo "  [warn] WSL detected — no native desktop wallpaper session is available by default."
    fi

    audit_linux_sessions

    if [[ "${MODE}" == "check" ]]; then
        echo ""
        echo "Install target: ${target_bin}"
        echo "Release source: ${REPO} (${CHANNEL}, linux-${arch})"
        if path_contains "${bin_dir}"; then
            echo "PATH check:     OK (${bin_dir} is on PATH)"
        else
            echo "PATH check:     WARNING (${bin_dir} is NOT on PATH)"
        fi
        return 0
    fi

    if [[ "${MODE}" == "uninstall" ]]; then
        if has_cmd systemctl && [[ -f "${systemd_unit}" ]]; then
            systemctl --user disable wust-restore.service >/dev/null 2>&1 || true
            rm -f "${systemd_unit}"
            systemctl --user daemon-reload >/dev/null 2>&1 || true
            echo "Removed ${systemd_unit}"
        elif [[ -f "${systemd_unit}" ]]; then
            rm -f "${systemd_unit}"
            echo "Removed ${systemd_unit}"
        fi
        for path in "${autostart_desktop}" "${app_desktop}" "${target_bin}"; do
            if [[ -f "${path}" ]]; then
                rm -f "${path}"
                echo "Removed ${path}"
            fi
        done
        echo "User wallpaper library preserved at ${data_dir}/wust"
        return 0
    fi

    if [[ "${arch}" == unsupported:* ]]; then
        echo "error: unsupported architecture: ${arch#unsupported:}" >&2
        exit 1
    fi

    echo ""
    mkdir -p "${bin_dir}" "${data_dir}/applications"
    if [[ -n "${FROM_BINARY}" ]]; then
        if [[ ! -f "${FROM_BINARY}" ]]; then
            echo "error: binary not found: ${FROM_BINARY}" >&2
            exit 1
        fi
        install -m 0755 "${FROM_BINARY}" "${target_bin}"
    elif [[ "${FROM_SOURCE}" -eq 1 ]]; then
        if ! has_cmd cargo; then
            echo "error: cargo not found on PATH; remove --from-source to download a prebuilt binary" >&2
            exit 1
        fi
        echo "Building wust-app (release, Linux)..."
        (cd "${REPO_ROOT}" && cargo build --release -p wust-app --bin wust-app)
        install -m 0755 "${REPO_ROOT}/target/release/wust-app" "${target_bin}"
    else
        download_prebuilt "linux" "${arch}" "${target_bin}"
    fi
    echo "Installed binary: ${target_bin}"

    cat >"${app_desktop}" <<EOF
[Desktop Entry]
Type=Application
Name=Wust
Comment=Static wallpaper manager
Exec=${target_bin}
Categories=Settings;DesktopSettings;
Terminal=false
EOF
    echo "Installed launcher: ${app_desktop}"

    if [[ "${NO_AUTOSTART}" -eq 0 ]]; then
        if [[ "${FOUND_UWSM}" -eq 1 ]]; then
            mkdir -p "${config_dir}/systemd/user"
            cat >"${systemd_unit}" <<EOF
[Unit]
Description=Restore active Wust static wallpaper
After=graphical-session.target
PartOf=graphical-session.target
ConditionEnvironment=UWSM_FINALIZE_VARNAMES

[Service]
Type=oneshot
ExecStart=${target_bin} --restore

[Install]
WantedBy=graphical-session.target
EOF
            echo "Installed systemd unit: ${systemd_unit}"
            if has_cmd systemctl; then
                systemctl --user daemon-reload
                systemctl --user enable wust-restore.service
                echo "Enabled systemd --user unit: wust-restore.service (uwsm sessions only)"
            else
                echo "WARNING: systemctl not found; enable wust-restore.service manually."
            fi
        fi

        if [[ ${#FOUND_XDG_DES[@]} -gt 0 ]]; then
            local only_show_in
            only_show_in="$(IFS=';'; echo "${FOUND_XDG_DES[*]}")"
            mkdir -p "${config_dir}/autostart"
            cat >"${autostart_desktop}" <<EOF
[Desktop Entry]
Type=Application
Name=Wust Wallpaper Restore
Exec=${target_bin} --restore
OnlyShowIn=${only_show_in};
NoDisplay=true
EOF
            echo "Installed XDG autostart: ${autostart_desktop} (OnlyShowIn=${only_show_in};)"
        fi

        if [[ ${#FOUND_MANUAL_WMS[@]} -gt 0 ]]; then
            echo ""
            echo "Manual autostart notes (dotfiles are not modified automatically):"
            local wm
            for wm in "${FOUND_MANUAL_WMS[@]}"; do
                echo "  - ${wm}"
            done
        fi
    else
        echo "Skipped autostart setup (--no-autostart)."
    fi

    echo ""
    if path_contains "${bin_dir}"; then
        echo "Ready: run 'wust-app' or 'wust-app --restore'."
    else
        echo "WARNING: ${bin_dir} is not in PATH. Add it to your shell profile or run ${target_bin}."
    fi
}

main() {
    local os
    os="$(detect_os)"
    case "${os}" in
        linux) run_linux ;;
        windows) run_windows ;;
        unsupported:*)
            echo "error: unsupported operating system: ${os#unsupported:}" >&2
            exit 1
            ;;
    esac
}

main
