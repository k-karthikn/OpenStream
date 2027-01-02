# Manual verification

Run this checklist on Android, iOS, Windows and Linux. Record the device,
OS version, app revision and outcome for each run.

## App journey

- [ ] Launch the app and confirm the main screen displays.
- [ ] Open the extension list. Check the available extensions and selection state.
- [ ] Add a recipe from a published URL, then select and deselect it.
- [ ] Open extension management and check enable, disable, update and remove.
- [ ] Search with selected extensions. Check source status, filtering and sorting.
- [ ] Open a result, choose a release when prompted, and open it externally.
- [ ] Download direct media. Check progress, cancellation and the completed file.
- [ ] Change theme and accent, restart, and confirm the settings persist.
- [ ] Check narrow and wide layouts, keyboard navigation and back behavior.

## Platform notes

- Android and iOS require an installed app to handle external media links.
- Check file access using the platform's supported download or document location.
- On Windows and Linux, check the installed bundle from outside the build directory.
- Record unavailable flows as pending until the corresponding feature is connected.
- CI build evidence is configured in `.github/workflows/verify.yml`:
  - `linux`: release bundle, archive (`scripts/package-desktop.py`), and `.deb` (`scripts/package-linux-deb.py`)
  - `windows`: release bundle, archive, and Inno Setup installer (`packaging/windows/openstream.iss`) — requires Windows runner
  - `android`: release APK across `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`
  - iOS build configuration exists in the Xcode project and `scripts/build-ios-rust.sh`, but
    no iOS CI job is configured; manual macOS verification remains.

## Verification record (2027-01-02)

- Offline test suites (`cargo test --workspace`, `flutter test`, `scripts/check-boundaries.py`,
  and script unit tests) pass on Linux workstation.
- Linux release build and packaging verified locally:
  `dist/openstream-0.1.0-linux-x64.tar.gz` and `dist/openstream_0.1.0_amd64.deb`.
- Android release APK build verified locally:
  `build/app/outputs/flutter-apk/app-release.apk` (72.4 MB, 3 ABIs), and built by Verify CI
  run [53320909209](https://github.com/k-karthikn/OpenStream/actions/runs/53320909209).
- Windows release bundle, desktop archive, and Inno Setup installer built successfully by
  Verify CI run [53322391348](https://github.com/k-karthikn/OpenStream/actions/runs/53322391348)
  (Windows desktop-build job).
- iOS build is not run in CI; build configuration remains for manual macOS/device
  verification. Windows runtime/installer execution and hardware smoke checks remain pending.
