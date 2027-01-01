# Building OpenStream

The Rust workspace is in `rust/`. Install a current stable Rust toolchain with
rustfmt and Clippy, and Flutter with Dart. The lockfiles are committed.

## Verification

```sh
(cd rust && cargo fmt --all --check)
(cd rust && cargo clippy --workspace --all-targets --all-features --locked -- -D warnings)
(cd rust && cargo test --workspace --locked)
(cd rust && cargo doc --no-deps --workspace --locked)
flutter pub get
dart format --output=none --set-exit-if-changed .
flutter analyze
flutter test
```

## Native builds

Linux and Windows CMake builds compile and bundle the Rust bridge. Install Cargo
and the platform's Flutter desktop build dependencies first.

For Android, install the NDK selected by Flutter and add the Rust targets:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
flutter build apk
```

The Gradle build invokes Cargo for the three ABIs. On iOS, install Xcode and
add the targets for the intended device or simulator:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
flutter build ios
```

The iOS build phase creates a static bridge library. iOS and Windows builds
require their respective operating systems for verification.

## Bridge generation

Install `flutter_rust_bridge_codegen` version 2.13.0 and run
`flutter_rust_bridge_codegen generate` from the repository root after changing
the bridge API. Commit the generated Rust and Dart files together.
