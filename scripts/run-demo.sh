#!/usr/bin/env bash
# Dependencies: libwayland-dev libegl1-mesa-dev libxkbcommon-dev, Rust, a Linux desktop.
# Keep core, sdk and shell checked out beside each other.
set -euo pipefail
shell_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cargo build --manifest-path "$shell_root/Cargo.toml" --bins --example test_app
cargo build --manifest-path "$shell_root/../core/Cargo.toml" --bin caros-core-api
cargo build --manifest-path "$shell_root/../apps/microphone-tests/Cargo.toml" --bins
runtime_dir="$(mktemp -d "${XDG_RUNTIME_DIR:?}/caros-demo.XXXXXX")"
export CAROS_CORE_SOCKET="$runtime_dir/core.sock"
export CAROS_WAYLAND_DISPLAY="caros-demo-$$"
core_pid=""
cleanup() {
    if [[ -n "$core_pid" ]]; then kill -TERM "$core_pid" 2>/dev/null || true; wait "$core_pid" || true; fi
    rm -rf -- "$runtime_dir"
}
trap cleanup EXIT
python3 - "$shell_root" "$runtime_dir/apps.json" "$CAROS_WAYLAND_DISPLAY" <<'PY'
import json,sys
root,path,display=sys.argv[1:]
apps=[]
for id,name in [('bb0c8c97-8616-4235-a837-f48dbe391948','Test app A'),('0a212d3d-a7ac-4b27-977c-24dc2ae2bb64','Test app B')]:
    apps.append(dict(id=id,name=name,executable=root+'/target/debug/examples/test_app',environment=dict(WAYLAND_DISPLAY=display,WINIT_UNIX_BACKEND='wayland',SLINT_BACKEND='winit-software',CAROS_APP_ID=id,CAROS_APP_NAME=name)))
from pathlib import Path
sys.path.insert(0, str(Path(root).parent / 'apps/microphone-tests/scripts'))
from registration import add_microphone_apps
manifest = dict(apps=apps)
add_microphone_apps(manifest, display, Path(path).parent / 'core.sock')
with open(path,'w') as f: json.dump(manifest,f)
PY
"$shell_root/../core/target/debug/caros-core-api" --socket "$CAROS_CORE_SOCKET" --manifest "$runtime_dir/apps.json" &
core_pid=$!
"$shell_root/target/debug/caros-shell"
