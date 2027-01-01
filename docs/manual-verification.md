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
