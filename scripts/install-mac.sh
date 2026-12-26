#!/bin/bash
# Puts the newest Peel on a Mac and opens it. After that it updates itself. Type this in Terminal:
#   curl -fsSL https://github.com/DanielHosseini/Peel/releases/latest/download/install-mac.sh | bash
# macOS stops apps like this one when a browser downloads them, as Peel isn't registered with Apple. This way it doesn't.
set -euo pipefail

# What Peel is allowed to do on this Mac goes by this line in its signature.
identity() { codesign -d -r- "$1" 2>/dev/null | grep '^designated' || true; }

# All of it is one function, so that nothing happens when only half of this file arrives.
main() {
  local from="https://github.com/DanielHosseini/Peel/releases/latest/download" to=/Applications work app
  [ "$(uname)" = Darwin ] || { echo "This only works on a Mac."; exit 1; }
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 13 ] || { echo "Peel needs macOS 13 or newer."; exit 1; }
  [ -w "$to" ] || { to="$HOME/Applications"; mkdir -p "$to"; }
  app="$to/Peel.app"
  work="$(mktemp -d)"
  # shellcheck disable=SC2064
  trap "rm -rf '$work'" EXIT

  echo "Getting Peel…"
  curl -fL --proto '=https' --progress-bar -o "$work/app.tar.gz" "$from/Peel.app.tar.gz"
  tar -xzf "$work/app.tar.gz" -C "$work"
  codesign --verify --strict "$work/Peel.app" || { echo "The download is damaged. Try again."; exit 1; }

  # A permission given to a Peel with another signature would only be a switch that does nothing, so macOS forgets it and asks again.
  if [ -d "$app" ] && [ "$(identity "$app")" != "$(identity "$work/Peel.app")" ]; then tccutil reset ScreenCapture gg.peelapp >/dev/null 2>&1 || true; fi
  pkill -x peel || true
  sleep 1
  rm -rf "$app"
  mv "$work/Peel.app" "$app"
  open "$app"
  echo "Peel is in $to and open now. It gets new versions by itself."
}
main
