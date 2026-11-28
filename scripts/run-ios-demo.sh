#!/usr/bin/env bash
set -euo pipefail
shell_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
export CAROS_THEME_PATH="$shell_root/themes/ios-inspired"
exec "$shell_root/scripts/run-demo.sh"
