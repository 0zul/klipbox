#!/usr/bin/env sh
# Klipbox shell alias:
#   - `klipbox` (no args) -> opens the Klipbox desktop GUI
#   - `klipbox <cmd> ...` -> forwards to `klipbox-cli`
set -e
SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
APP_DIR="$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)"

if [ "$#" -eq 0 ]; then
  if [ "$(uname -s)" = "Darwin" ]; then
    APP_BUNDLE="$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)"
    if [ -d "$APP_BUNDLE" ] && [ "${APP_BUNDLE%.app}" != "$APP_BUNDLE" ]; then
      open -a "$APP_BUNDLE"
    else
      open -a "Klipbox"
    fi
  else
    nohup "$APP_DIR/klipbox" >/dev/null 2>&1 &
  fi
  exit 0
fi

exec "$SCRIPT_DIR/klipbox-cli" "$@"
