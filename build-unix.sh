#!/bin/bash
# Pacchetti Linux e macOS di Lettore Musicale CP.
# Uso: ./build-unix.sh linux   oppure   ./build-unix.sh macos
set -euo pipefail
cd "$(dirname "$0")"
VERSION=$(grep -m1 '^version = ' Cargo.toml | sed 's/.*"\(.*\)"/\1/')
mkdir -p dist

# Estrae le PNG incorporate nell'icona .ico generata da build.rs
# (target/icons/app-azzurro.ico): icona vera del programma, nessuna
# immagine inventata. Scrive icon-<dim>.png nella cartella data.
extract_icons() {
    python3 - "$1" <<'PY'
import struct, sys, os
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
data = open("target/icons/app-azzurro.ico", "rb").read()
count = struct.unpack_from("<H", data, 4)[0]
for i in range(count):
    off = 6 + 16 * i
    size, pos = struct.unpack_from("<II", data, off + 8)
    png = data[pos:pos + size]
    # dimensione dalla intestazione PNG (larghezza a offset 16)
    dim = struct.unpack_from(">I", png, 16)[0]
    open(os.path.join(out, f"icon-{dim}.png"), "wb").write(png)
PY
}

case "${1:-}" in
linux)
    cargo build --release
    extract_icons target/unix-icons
    PKG="LettoreMusicaleCP-$VERSION-linux-x86_64"
    rm -rf "dist/$PKG"
    mkdir -p "dist/$PKG"
    cp target/release/lettore-musicale "dist/$PKG/LettoreMusicaleCP"
    cp target/unix-icons/icon-256.png "dist/$PKG/icon.png"
    cat > "dist/$PKG/LettoreMusicaleCP.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Lettore Musicale CP
Comment=Lettore musicale multipiattaforma per Windows, Linux e Mac
Exec=LettoreMusicaleCP %F
Icon=lettore-musicale-cp
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/opus;audio/mp4;audio/aac;audio/x-aiff;audio/x-mpegurl;
EOF
    cat > "dist/$PKG/LEGGIMI.txt" <<EOF
Lettore Musicale CP $VERSION per Linux (x86_64)

Avvio: estrai l'archivio e avvia ./LettoreMusicaleCP
Puoi anche passare file audio o playlist da riga di comando,
oppure trascinarli sulla finestra.

Dipendenze di sistema (presenti in quasi tutte le distribuzioni
desktop): ALSA (libasound2), libxkbcommon e libxkbcommon-x11,
Wayland/X11 e OpenGL. Su Debian/Ubuntu, se mancano:
  sudo apt install libasound2 libxkbcommon0 libxkbcommon-x11-0

Menu applicazioni (facoltativo):
  mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
  cp icon.png ~/.local/share/icons/hicolor/256x256/apps/lettore-musicale-cp.png
  sed "s|^Exec=.*|Exec=\$PWD/LettoreMusicaleCP %F|" LettoreMusicaleCP.desktop > ~/.local/share/applications/lettore-musicale-cp.desktop

Impostazioni salvate in ~/.config/LettoreMusicaleCP/
Nota: WMA su Linux richiede ffmpeg installato; gli altri formati
sono letti direttamente dal programma. Voce tasto destro Esplora
file, anteprima barra applicazioni e icone abbinate sono funzioni
solo Windows.
EOF
    tar -czf "dist/$PKG.tar.gz" -C dist "$PKG"
    rm -rf "dist/$PKG"
    ls -l dist
    ;;
macos)
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    cargo build --release --target aarch64-apple-darwin
    cargo build --release --target x86_64-apple-darwin
    extract_icons target/unix-icons
    APP="dist/Lettore Musicale CP.app"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    lipo -create \
        target/aarch64-apple-darwin/release/lettore-musicale \
        target/x86_64-apple-darwin/release/lettore-musicale \
        -output "$APP/Contents/MacOS/LettoreMusicaleCP"
    chmod +x "$APP/Contents/MacOS/LettoreMusicaleCP"
    # Icona .icns dalle PNG vere dell'icona del programma.
    ICONSET="target/AppIcon.iconset"
    rm -rf "$ICONSET"; mkdir -p "$ICONSET"
    cp target/unix-icons/icon-16.png  "$ICONSET/icon_16x16.png"
    cp target/unix-icons/icon-32.png  "$ICONSET/icon_16x16@2x.png"
    cp target/unix-icons/icon-32.png  "$ICONSET/icon_32x32.png"
    cp target/unix-icons/icon-64.png  "$ICONSET/icon_32x32@2x.png"
    cp target/unix-icons/icon-128.png "$ICONSET/icon_128x128.png"
    cp target/unix-icons/icon-256.png "$ICONSET/icon_128x128@2x.png"
    cp target/unix-icons/icon-256.png "$ICONSET/icon_256x256.png"
    iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
    cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Lettore Musicale CP</string>
    <key>CFBundleDisplayName</key><string>Lettore Musicale CP</string>
    <key>CFBundleIdentifier</key><string>com.peppecp.lettoremusicalecp</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>LettoreMusicaleCP</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
    PKG="LettoreMusicaleCP-$VERSION-macos-universal.zip"
    rm -f "dist/$PKG"
    ditto -c -k --keepParent "$APP" "dist/$PKG"
    rm -rf "$APP"
    ls -l dist
    ;;
*)
    echo "Uso: $0 linux|macos" >&2
    exit 1
    ;;
esac
