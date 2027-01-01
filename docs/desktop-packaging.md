# Desktop packaging

Build the release bundle on its target operating system, then archive the complete bundle.

```bash
flutter build linux --release
python3 scripts/package-desktop.py linux build/linux/x64/release/bundle
```

On Windows, run the following from the repository root.

```powershell
flutter build windows --release
python scripts/package-desktop.py windows build/windows/x64/runner/Release
```

Archives are written to `dist/` using the version in `pubspec.yaml`. Linux uses a
compressed tar archive and Windows uses ZIP. For an ARM64 build, pass `--arch arm64`.
Use `--output` to choose another destination outside the bundle. Extract all files
into the same directory before launching the application.

The desktop CI jobs also build native packages.

```bash
python3 scripts/package-linux-deb.py build/linux/x64/release/bundle 0.1.0
```

The Debian package installs the bundle under `/opt/openstream` and adds a desktop
launcher. Use `--arch arm64` for an ARM64 bundle.

On Windows, compile `packaging/windows/openstream.iss` with Inno Setup 6.
Pass `AppVersion`, `BundleDir` and `OutputDir` as compiler definitions.
The CI job supplies these values and uploads the installer alongside the archive.
Signing remains a release task.
