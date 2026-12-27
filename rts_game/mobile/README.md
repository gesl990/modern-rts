# Mobile shells

The entire game lives in the shared Rust library (`crate-type = ["staticlib", "cdylib", "rlib"]`).
Both mobile shells call `rts_game::run()`; no gameplay code is duplicated.

## Android

`android/AndroidManifest.xml` declares a `NativeActivity` that loads the `rts_game` shared library.

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --manifest-path ../Cargo.toml --target aarch64-linux-android
```

The manifest is copied next to the generated Gradle project when packaging, and the game runs in
sensor-landscape orientation with the `assets/audio` folder bundled as APK assets.

## iOS

`ios/project.yml` is an XcodeGen specification (run `xcodegen generate` in `ios/` to create
`RtsGame.xcodeproj`). Its pre-build phase builds `librts_game.a` for `aarch64-apple-ios`; the Xcode
target links that static library and `Info.plist` sets the bundle id and Metal requirement.

```bash
rustup target add aarch64-apple-ios
cd ios && xcodegen generate
open RtsGame.xcodeproj
```

Set your signing team in Xcode and build. Shaders, fonts and procedural audio assets are
cross-platform and ship inside the app bundle (`assets/audio`).
