# Desktop Settings for Denial

A separate Settings app for Denial 0.7.12, from [Licorice Plugins](https://github.com/licorice-plugins). Start from **Desktop Settings for Denial** in the app launcher. On a desktop there is a Quick page and a nine-section rail (Quick, General, Bar, Background, Interface, Services, Plugins, Advanced, About); the optional plugin asks Denial to open the app centered and floating at up to 1000 × 698 logical pixels. A PC window keeps its title bar, with the PC badge, dragging and Close, at every width; below 800 pixels the rail and page become one pane under it, with the Quick controls stacked above the page list. Starting Settings again after closing it opens a new window, even while earlier work is still finishing. On a phone the app opens on its own Quick settings screen, marked **Phone view**: a permanent search field, Wallpaper & style, common controls, the phone's own settings and grouped links to every other page.

The native app reuses the Settings catalog and renderers from the Denial 0.7.12 package source lock. It reads the live Denial appearance and wallpapers and uses the same revisioned settings document, device services and plugin option descriptions as the original app. A change shows at once, and a change Denial refuses returns to the last confirmed value with a note. Use the title bar to move the desktop window. Use Ctrl+Tab or Ctrl+Page Up and Ctrl+Page Down to switch sections. Search includes catalog settings and discoverable plugin options. The Quick page offers direct system controls and links to the detailed pages. Pinned destinations and the recent appearance and layout history live in the app's own XDG state directory. History records only labels after a successful document update.

The executable accepts a page ID either bare or as `--page=<id>`, including `wifi`, `bluetooth`, `mobile`, `power`, `charging`, `app:<desktop-id>` and `android-app:<package>` when available. Requests to a running instance carry the page and Wayland activation token to the same window.

**Accent colour.** The first swatch, marked Default, is the purple that Denial comes with (`#6B3F73`). The six presets and Wallpaper are still there. The last swatch, "Choose any colour", and the Custom tile open a picker with a colour field, a hue strip and a hex field. Nothing is saved until Apply.

**Plugins.** This is the Plugins page of Denial's own Settings, with the same page source. On a PC it has its own item in the rail; on a phone it is under System, as in Denial's own Settings. It appears when the plugin manager is available or a running plugin has options, which is Denial's rule. Switches on this page take effect with Apply; the options of a plugin are saved directly.

## Screenshots

<p align="center">
  <img src="docs/screenshots/quick.png" width="49%" alt="The Quick page: theme, accent, surfaces and bar position">
  <img src="docs/screenshots/accent-picker.png" width="49%" alt="The accent colour picker with a colour field, a hue strip and a hex field">
  <img src="docs/screenshots/wallpaper-style.png" width="49%" alt="The Wallpaper and style page">
  <img src="docs/screenshots/desktop-layout.png" width="49%" alt="The Desktop layout page">
  <img src="docs/screenshots/plugins.png" width="49%" alt="The Plugins page">
  <img src="docs/screenshots/shortcuts.png" width="49%" alt="The Shortcuts page">
  <img src="docs/screenshots/search.png" width="49%" alt="Search results for blur, with plugin options first">
  <img src="docs/screenshots/phone.png" width="32%" alt="The Quick settings screen in Phone view">
</p>

Real captures of the running app, taken before it got its current name and logo.

## Install

You need Denial 0.7.12, the build prerequisites and the two source trees listed under [Build and verify](#build-and-verify-without-a-running-denial-session).

```sh
git clone https://github.com/licorice-plugins/licorice_desktop_settings.git
git clone https://github.com/denialwm/denial-apps.git
git -C denial-apps checkout 1a91d9e3749c487d2a04b1e8fa43e889bb9f244f
git clone https://github.com/denialwm/gpui.git
git -C gpui checkout 559328586ce062d375fa6e79be13d8a8468b5ac4
cd licorice_desktop_settings
systemd-run --user --scope -p CPUQuota=300% -p MemoryMax=8G \
  nice -n 19 tools/build-app ../denial-apps ../gpui release
tools/install --shell
```

Do not use `sudo`. With `--shell` the shell's own Settings buttons open this app too, from your next login on; leave it out to change launchers only. `tools/install` writes these files, all in your own folders:

| File | Purpose |
| --- | --- |
| `~/.local/bin/licorice-desktop-settings` | The app |
| `~/.local/share/applications/io.github.licorice_plugins.DesktopSettings.desktop` | Its launcher entry |
| `~/.local/share/applications/org.denialwm.Settings.desktop` | Your own copy of the entry of Denial's Settings, which opens this app instead |

With `--shell` it also adds one line to the file your login reads, described below.

`XDG_BIN_HOME`, `XDG_DATA_HOME` and `XDG_STATE_HOME` are respected. If you already had your own `org.denialwm.Settings.desktop`, it is kept aside and `tools/uninstall` puts it back. `tools/install --keep-stock` leaves Denial's entry alone and only adds the app. Run `tools/install` again after a new build to update. Close the app first, or the old version stays open until you do.

The plugin in `plugin/` is optional. It only makes the PC window open floating and centered. Add that folder on the Plugins page, or with `denial-plugins add "$PWD/plugin"`, and apply.

### If you had it as `denial-desktop-settings`

Close the app, build the new one as above and run `tools/install`. It finds the earlier install and replaces it: the old program and launcher entry go away, your pins and recent changes move along, your own Settings entry stays kept for `tools/uninstall`, and a login line that `--shell` added is rewritten. Until you log in again, the shell's own buttons reach the new app through a link under the old name; run `tools/install` or `tools/uninstall` once more after that login to remove the link.

The window rule plugin has a new package name too. If you had added it, swap it from this folder:

```sh
denial-plugins remove denial_desktop_settings && denial-plugins add "$PWD/plugin" && denial-plugins apply
```

### What opens this app after installing

| You use | Opens |
| --- | --- |
| The app launcher, dock or home icon of Settings or Desktop Settings for Denial | This app |
| The settings button of the shell's quick settings | This app |
| Plugins that open Settings through its launcher entry | This app |
| The desktop shell's own Settings button and shortcut, long presses in quick settings, Wi-Fi, Bluetooth, display and volume details, power, app information, and plugins that open the power page | This app with `--shell`, after logging in again; Denial's Settings without it |
| The Welcome tour, commands that name `/usr/bin/denial-settings` or `/usr/lib/denial-apps/settings`, D-Bus calls to `org.denialwm.Settings` | Denial's Settings, always |

**`--shell`: the shell's own buttons too.** The shell starts the program named in `DENIAL_SETTINGS_BINARY`, and `denial-session` keeps a value that is already set. `tools/install --shell` adds one line that sets it to the file your login reads: `~/.profile` for fish and sh, the bash file that exists or else `~/.profile`, and `~/.zprofile` for zsh. It works from the next login on. If the app is missing, the line does nothing and Denial's Settings opens.

The shell passes the page it wants, such as `power`, `wifi` or `app:<desktop-id>`, and the app opens on it. Denial's first-run Welcome uses the same variable; this app hands it over to Denial's own Settings.

This was tested with SDDM's login script. Another login screen may not read these files. If the shell's buttons still open Denial's Settings after logging in again, `echo $DENIAL_SETTINGS_BINARY` in a terminal shows what the session uses.

### Roll back

```sh
tools/uninstall          # keeps your pins and recent changes
tools/uninstall --purge  # removes those too
```

Launchers open Denial's own Settings again at once. The line that `--shell` added is removed too; the shell's own buttons use Denial's Settings from then on as well. If your current login still names this app, a link to Denial's Settings stays in its place; run `tools/uninstall` again after your next login to remove it. Remove the plugin on the Plugins page if you added it. Your Denial settings are in Denial's own document, which both apps share, so they stay as they are.

If the app fails to start, `tools/uninstall` works without it, and `/usr/bin/denial-settings` always opens Denial's Settings.

## Build and verify without a running Denial session

Use the source trees pinned below, the normal GPUI build prerequisites, Cargo and `dbus-run-session`. The command stages only the app build inputs in a scratch directory. Cargo builds the Settings binary and its dependencies with the pinned lockfile. The script neither starts nor registers the application.

```sh
CARGO_PROFILE_DEV_DEBUG=0 systemd-run --user --scope -p CPUQuota=300% -p MemoryMax=8G \
  nice -n 19 tools/build-app DENIAL_APPS_SOURCE GPUI_SOURCE verify
```

- [denial-apps 1a91d9e](https://github.com/denialwm/denial-apps/tree/1a91d9e3749c487d2a04b1e8fa43e889bb9f244f)
- [GPUI 5593285](https://github.com/denialwm/gpui/tree/559328586ce062d375fa6e79be13d8a8468b5ac4)

`verify` builds a debug app, runs the unit tests, and then opens the window on GPUI's test platform with folders and buses of its own to test scrolling, the picker, the Plugins section and plugin options. The app is written to `.build/debug/licorice-desktop-settings`, or `.build/release/` for `release`. The window rule is in `plugin/`. For plugin-only checks, make a temporary copy of `plugin/` and use pub overrides pointing to the matching Denial Flutter build kit's existing `denial_sdk` and `denial_flutter_sdk` packages. Run `flutter pub get`, `flutter analyze --no-pub` and `flutter test --no-pub --concurrency=2` in that copy. The Flutter test command needs a compatible prebuilt Denial debug engine with `flutter_tester`. The release kit can run analysis.

Analysis does not show whether Denial accepts the package as a plugin. To check that without touching the session or the saved plugin selection, use a separate state folder:

```sh
state=$(mktemp -d)
denial-plugins --state "$state" defaults
denial-plugins --state "$state" add "$PWD/plugin"
denial-plugins --state "$state" plan --json
```

`plan` stops before compiling and activating. It must exit with 0 and list `licorice_desktop_settings` under `discovery`.

## Compatibility and verification boundaries

- The app has its own D-Bus and window identity and can run beside Denial's Settings. Which callers open which app is listed under [What opens this app after installing](#what-opens-this-app-after-installing). Nothing in Denial itself, its SDK or its system files is changed.
- PC or phone comes from `DENIAL_SHELL_PROFILE`, which Denial's session validates and exports to what it starts. Width only decides between one and two panes on a PC. The profile names the session and not the output, so a window on a monitor docked to a phone still shows the phone view. A process started outside the session environment has no profile and counts as a PC. The phone view stays in one pane, at most 720 pixels wide, on tablets and in landscape, and its title bar does not drag. The separate desktop window rule is first-match, so a rule earlier in composition can win.
- The app uses native alpha and the live Denial theme roles. It relies on Denial to composite blur and Glass behind the window. The preview tiles illustrate the choices and do not render the compositor's frost or edge treatment. Contrast over busy wallpaper, Glass and Blur appearance, work-area clamping with panels, pointer drag, rotation, keyboard insets, window focus and docking require session testing.
- The inherited catalog covers 36 declared pages and 209 declared controls. Unavailable and hidden entries remain gated. On a PC the app also hides seven settings that only a phone uses, and says PC where Denial's Settings says phone; REVIEW.md lists both. Hardware workflows, privileged operations, third-party plugin behavior and real display rollback require session testing. Plugin search opens the matching plugin page, including hits from its described rows. Pins are page-level and history tracks the supported appearance and layout labels. Accessibility across all inherited controls remains unverified.
- The static hero uses the wallpaper service's available still preview. Live video wallpaper playback is outside the preview. Native compositor materials and positioning do not have an isolated end-to-end verification result.

See PROVENANCE.md and LICENSE.md for attribution and license terms.

Licorice Plugins is not affiliated with the Denial project, and this is not an official Denial app. Denial™ and the Denial logo are trademarks of Doctor Logix.
