#!/bin/bash
# Builds Peel on a Mac, puts it in Applications and opens it. Run it again for a newer version.
# Apple's tools only run on a Mac, so Windows can't make this app. It needs no Node: the interface comes ready made in `build`.
# With --pack it only makes Peel.app.tar.gz, for every kind of Mac and signed with the certificate in MAC_CERTIFICATE. That is what GitHub does for a release.
set -euo pipefail
cd "$(dirname "$0")/.."
say() { printf '\n%s\n' "$1"; }
pack=0; [ "${1:-}" != --pack ] || pack=1
# Kept out of the environment, so that no library that is built along can read it.
if [ "$pack" = 1 ]; then certificate="${MAC_CERTIFICATE:?The certificate for releases is missing.}"; unset MAC_CERTIFICATE; fi

[ "$(uname)" = Darwin ] || { say "This part only works on a Mac."; exit 1; }
[ -f build/index.html ] || { say "The folder named build is missing. Unpack Peel-Mac.tar.gz again."; exit 1; }
if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install || true
  say "Apple’s command line tools are missing. Click Install in the window that just opened, wait until it’s done, and run this again."
  exit 1
fi
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null; then
  say "Getting Rust, which builds Peel…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
elif command -v rustup >/dev/null; then
  # A newer Peel can need a newer Rust. Without internet the one that is here may still do.
  say "Looking for a newer Rust…"
  rustup update stable --no-self-update || true
else
  say "Your Rust didn’t come from rustup, so it isn’t updated here. If the next step wants a newer one, update it the way you installed it."
fi

say "Building Peel. The first time takes several minutes…"
# The oldest macOS it is made for. League itself wants 13 from January 2027 on.
export MACOSX_DEPLOYMENT_TARGET=13.0
# What was built before is kept outside this folder, so a newer Peel from another folder is ready much sooner.
out="$HOME/Library/Caches/peel-build"
# Files unpacked over older ones can look older than the last build, and then Rust would skip them.
touch src-tauri/build.rs src-tauri/src/lib.rs src-tauri/src/main.rs
# Rust writes the path of every library into the program, and with it your user name. This turns it into ~.
build() { (cd src-tauri && CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~" cargo build --release --locked --features tauri/custom-protocol --target-dir "$out" "$@"); }
if [ "$pack" = 1 ]; then
  both=(aarch64-apple-darwin x86_64-apple-darwin)
  rustup target add "${both[@]}"
  build --target "${both[0]}" --target "${both[1]}"
  mkdir -p "$out/release"
  lipo -create -output "$out/release/peel" "$out/${both[0]}/release/peel" "$out/${both[1]}/release/peel"
  to="$(mktemp -d)"
else
  build
  to="${PEEL_APPS:-/Applications}"
  [ -w "$to" ] || { to="$HOME/Applications"; mkdir -p "$to"; }
fi
app="$to/Peel.app"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)"
pkill -x peel || true
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$out/release/peel" "$app/Contents/MacOS/peel"
cp src-tauri/icons/icon.icns "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>gg.peelapp</string>
  <key>CFBundleName</key><string>Peel</string>
  <key>CFBundleDisplayName</key><string>Peel</string>
  <key>CFBundleExecutable</key><string>peel</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Every release has the same certificate, so the permission to look at the game stays when Peel updates itself. It isn't one from Apple, so a browser can't download this app.
if [ "$pack" = 1 ]; then
  umask 077
  work="$(mktemp -d)"; ring="$work/release.keychain-db"; pass="$(/usr/bin/openssl rand -hex 24)"
  printf '%s\n' "$certificate" > "$work/both.pem"
  /usr/bin/openssl pkcs12 -export -in "$work/both.pem" -name Peel -out "$work/both.p12" -passout "pass:$pass"
  security create-keychain -p "$pass" "$ring"
  security set-keychain-settings "$ring"
  security unlock-keychain -p "$pass" "$ring"
  security import "$work/both.p12" -k "$ring" -P "$pass" -T /usr/bin/codesign
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pass" "$ring" >/dev/null
  rm -f "$work/both.pem" "$work/both.p12"
  security list-keychains -d user -s "$ring" login.keychain-db
  chmod -R go+rX "$app"
  xattr -cr "$app"
  codesign --force --keychain "$ring" --sign Peel "$app"
  codesign --verify --strict --verbose=2 "$app"
  codesign -d -r- "$app"
  lipo -info "$app/Contents/MacOS/peel"
  security delete-keychain "$ring"
  # Without macOS' own notes about each file, which would lie beside the app as extra files elsewhere.
  COPYFILE_DISABLE=1 tar -czf Peel.app.tar.gz -C "$to" Peel.app
  say "Peel.app.tar.gz is ready."
  exit 0
fi

# Signed for this Mac only. Another Mac would refuse a copy of it, so build it there too.
# macOS ties the permission to look at the game to the signature. So this Mac gets a certificate of its own, made once and kept in a keychain
# of its own, and the permission stays when Peel is built again. Your own keychain and what your Mac trusts stay as they are.
# Any program that you run yourself could sign with it too, and then have the same permission. Other people on this Mac can't.
# To undo: security delete-keychain ~/Library/Keychains/peel-signing.keychain-db; rm ~/Library/Keychains/peel-signing.password
name="Peel on this Mac"
ring="$HOME/Library/Keychains/peel-signing.keychain-db"
word="$HOME/Library/Keychains/peel-signing.password"
notes="$(mktemp)"
# Every step needs the one before it. `set -e` does nothing in here, as the result is looked at below.
make_certificate() (
  umask 077
  work="$(mktemp -d)" || exit 1
  trap 'rm -rf "$work"' EXIT
  printf '[req]\ndistinguished_name=dn\nx509_extensions=ext\nprompt=no\n[dn]\nCN=%s\n[ext]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n' "$name" > "$work/conf" &&
  pass="$(/usr/bin/openssl rand -hex 24)" && [ -n "$pass" ] &&
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -config "$work/conf" -keyout "$work/key" -out "$work/cert" &&
  /usr/bin/openssl pkcs12 -export -inkey "$work/key" -in "$work/cert" -name "$name" -out "$work/both.p12" -passout "pass:$pass" &&
  security create-keychain -p "$pass" "$ring" &&
  security set-keychain-settings "$ring" &&
  security unlock-keychain -p "$pass" "$ring" &&
  security import "$work/both.p12" -k "$ring" -P "$pass" -T /usr/bin/codesign &&
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pass" "$ring" >/dev/null &&
  # Last, so that a certificate counts as made only when it is finished.
  printf '%s\n' "$pass" > "$word"
)
# A permission for an older signature would only be a switch that does nothing, so macOS forgets it and asks again.
forget() { tccutil reset ScreenCapture gg.peelapp >/dev/null 2>&1 || true; }
drop_certificate() { security delete-keychain "$ring" >/dev/null 2>&1 || rm -f "$ring"; rm -f "$word"; }
sign_once() {
  if ! { [ -f "$ring" ] && [ -f "$word" ]; }; then
    drop_certificate
    make_certificate || { drop_certificate; return 1; }
    forget
  fi
  # codesign finds the certificate only in a listed keychain, so ours is in that list for this moment.
  security unlock-keychain -p "$(cat "$word")" "$ring" && security list-keychains -d user -s "${lists[@]}" "$ring" &&
  codesign --force --keychain "$ring" --sign "$name" "$app"
}
sign_with_certificate() (
  lists=()
  while IFS= read -r line; do lists+=("$line"); done < <(security list-keychains -d user | sed -E 's/^ *"(.*)"$/\1/' | grep -vxF "$ring")
  # Without your own keychains in that list something is odd here, and then nothing is changed.
  [ "${#lists[@]}" -gt 0 ] || { echo "No keychains found."; exit 1; }
  # Your list is put back in any case, also when you stop this script.
  trap 'security list-keychains -d user -s "${lists[@]}"' EXIT
  trap 'exit 130' INT TERM
  # A certificate from before that no longer works is made anew, once.
  had=0; [ -f "$ring" ] && had=1
  sign_once || { [ "$had" = 1 ] && drop_certificate && sign_once; }
)
xattr -cr "$app"
signed=0
sign_with_certificate >"$notes" 2>&1 || signed=$?
[ "$signed" != 130 ] || exit 130
if [ "$signed" != 0 ]; then
  codesign --force --sign - "$app"
  # This signature is another one after every build.
  forget
  say "macOS will ask again whether Peel may see your screen, as it couldn’t be signed with a certificate. This is why:"
  tail -n 5 "$notes"
fi
rm -f "$notes"
# macOS sometimes starts a program from the menu bar again right after it was closed, and that would still be the old one.
pkill -x peel || true
sleep 1
open "$app"
say "Peel is in $to and open now."
