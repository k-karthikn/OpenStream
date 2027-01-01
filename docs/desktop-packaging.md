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

The desktop CI jobs produce these archives as artifacts. Native installers and signing
remain separate release tasks.
