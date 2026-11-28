#!/usr/bin/env bash
# Theme preview with an isolated Core, Settings, Spotify, Discord, and three placeholder apps.
set -euo pipefail
shell_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cargo build --locked --offline --manifest-path "$shell_root/Cargo.toml" --bin caros-shell --example test_app
cargo build --locked --offline --manifest-path "$shell_root/../core/Cargo.toml" --bin caros-core-api
cargo build --locked --offline --manifest-path "$shell_root/../apps/settings/Cargo.toml" --target-dir "$shell_root/target"
cargo build --locked --offline --manifest-path "$shell_root/../apps/spotify/Cargo.toml" --target-dir "$shell_root/target"
discord_features=()
# Use live account linking when the locally supplied SDK is installed.
discord_sdk_root="${DISCORD_SOCIAL_SDK_ROOT:-$shell_root/../apps/discord/.local/sdk}"
if [[ -f "$discord_sdk_root/lib/release/libdiscord_partner_sdk.so" ]]; then
    discord_features=(--features social-sdk)
fi
cargo build --locked --offline --manifest-path "$shell_root/../apps/discord/Cargo.toml" --target-dir "$shell_root/target" "${discord_features[@]}"
runtime_dir="$(mktemp -d "${XDG_RUNTIME_DIR:?}/caros-blank.XXXXXX")"
export CAROS_CORE_SOCKET="$runtime_dir/core.sock"
export CAROS_WAYLAND_DISPLAY="caros-blank-$$"
export CAROS_SHELL_CONFIG="$shell_root/examples/blank.json"
export CAROS_THEME_PATH="$shell_root/themes/blank"
core_pid=""
cleanup() {
    if [[ -n "$core_pid" ]]; then kill -TERM "$core_pid" 2>/dev/null || true; wait "$core_pid" || true; fi
    rm -rf -- "$runtime_dir"
}
trap cleanup EXIT
python3 - "$shell_root" "$runtime_dir/apps.json" "$CAROS_WAYLAND_DISPLAY" <<'PYAPPS'
import json, sys, uuid
root, path, display = sys.argv[1:]
apps = []
for name in ["Maps", "Spotify", "Phone", "Discord", "Weather", "Settings"]:
    app_id = str(uuid.uuid5(uuid.NAMESPACE_URL, "caros:placeholder:" + name))
    executable = {"Settings": "/target/debug/caros-settings", "Spotify": "/target/debug/caros-spotify", "Discord": "/target/debug/caros-discord"}.get(name, "/target/debug/examples/test_app")
    apps.append(dict(id=app_id, name=name, executable=root + executable,
        environment=dict(WAYLAND_DISPLAY=display, WINIT_UNIX_BACKEND="wayland",
            SLINT_BACKEND="winit-femtovg" if name == "Spotify" else "winit-software", CAROS_APP_ID=app_id, CAROS_APP_NAME=name)))
with open(path, "w") as output:
    json.dump(dict(apps=apps), output)
PYAPPS
"$shell_root/../core/target/debug/caros-core-api" --socket "$CAROS_CORE_SOCKET" --manifest "$runtime_dir/apps.json" &
core_pid=$!
"$shell_root/target/debug/caros-shell"
