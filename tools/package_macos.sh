#!/usr/bin/env bash
# Package Iron Frontier as a standard macOS .app bundle inside a double-clickable zip.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

ARCH="${MACOS_ARCH:-$(uname -m)}"
APP_NAME="IronFrontier"
BUNDLE_DIR="IronFrontier-macOS-${ARCH}"
BIN_SRC="${BIN_PATH:-target/release/modern_rts}"

OUT_ZIP="${OUT_ZIP:-IronFrontier-macOS-${ARCH}.zip}"
case "$OUT_ZIP" in
  /*) OUT_ZIP_ABS="$OUT_ZIP" ;;
  *)  OUT_ZIP_ABS="$ROOT/$OUT_ZIP" ;;
esac
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/ironfrontier-pkg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  cargo build --release
fi

PKG_ROOT="$STAGE/$BUNDLE_DIR"
APP_BUNDLE="$PKG_ROOT/${APP_NAME}.app"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

cp "$BIN_SRC" "$APP_BUNDLE/Contents/MacOS/modern_rts"
chmod 755 "$APP_BUNDLE/Contents/MacOS/modern_rts"
mkdir -p "$APP_BUNDLE/Contents/Resources/assets"
cp -R assets/icons assets/fonts assets/audio assets/brand "$APP_BUNDLE/Contents/Resources/assets/"
cp assets/fonts/OFL.txt "$APP_BUNDLE/Contents/Resources/FONT-LICENSE-OFL.txt"

# Generate .icns from the original 1024x1024 app icon.
ICONSET="$STAGE/app.iconset"
mkdir -p "$ICONSET"
SRC_ICON="assets/brand/app_icon.png"
for size in 16 32 64 128 256 512; do
  sips -z "$size" "$size" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP_BUNDLE/Contents/Resources/app.icns"

cat > "$APP_BUNDLE/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>IronFrontier</string>
  <key>CFBundleDisplayName</key><string>铁原前线：钢铁与算法</string>
  <key>CFBundleExecutable</key><string>modern_rts</string>
  <key>CFBundleIdentifier</key><string>com.gesl990.ironfrontier</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.3.0</string>
  <key>CFBundleVersion</key><string>3</string>
  <key>CFBundleIconFile</key><string>app.icns</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc re-sign bundle after packaging so Apple Silicon loader has a consistent signature.
codesign --force --deep --sign - "$APP_BUNDLE" 2>/dev/null || true

cat > "$PKG_ROOT/启动铁原前线.command" <<'CMD'
#!/bin/zsh
cd "$(dirname "$0")"
xattr -cr "IronFrontier.app" 2>/dev/null || true
open "IronFrontier.app" || "./IronFrontier.app/Contents/MacOS/modern_rts"
CMD
chmod 755 "$PKG_ROOT/启动铁原前线.command"

cat > "$PKG_ROOT/首次打开说明.txt" <<'TXT'
《铁原前线：钢铁与算法》(Iron Frontier: Steel & Algorithm) macOS 版

1. 解压本 zip 后，双击 IronFrontier.app 即可游玩（也可双击「启动铁原前线.command」）。
2. 因本软件未购买 Apple 开发者签名，首次打开若提示“无法验证开发者”：
   请按住 Control 点击 IronFrontier.app → 选择「打开」→ 再点「打开」即可。
   若提示“已损坏”，可在终端执行：xattr -cr "/path/to/IronFrontier.app" 后再打开。
3. 单人遭遇战：主菜单选择「单人遭遇战」→ 选阵营（重装合成旅 / 无人化分布式集群）、地图、AI 强度后部署。
4. 局域网对战：两台电脑接入同一局域网，进入「局域网对战」页（默认 UDP 端口 47830）：
   一台点「创建主机」，另一台点「搜索并加入」或输入主机 IP 加入；同一台电脑也可开两个窗口互测。
5. 本包内全部图标、3D 几何模型、音效与配乐均为程序化原创生成，与红色警戒等商业游戏无任何官方关联。
TXT

rm -f "$OUT_ZIP_ABS"
(
  cd "$STAGE"
  zip -q -r "$OUT_ZIP_ABS" "$BUNDLE_DIR"
)
echo "Created $OUT_ZIP_ABS"
