# Review evidence

## Revision 6: second live test

| Report | Cause | Change | Evidence |
| --- | --- | --- | --- |
| A colour cannot be chosen | The Custom tile and the "+" swatch on the Quick page opened the picker, and the same click then reached the page behind them, whose own click handler closes any open dialog. The picker never stayed open. The Custom accent colour row under Appearance worked. The tests of revision 5 opened the picker from code, not with a click, so they missed it. | Clicks on the Quick page's controls stop there (`tap` in `settings/parts.rs`), and close an open dialog as a click beside it does. | Reproduced with real pointer events on the revision 5 release binary, then repeated on this one (below). New window test `a_click_on_the_quick_page_opens_the_accent_picker` clicks both, drags in the field and clicks Apply, at 1000 and 360 px; with the fix taken out it fails with "the picker does not stay open". |
| Denial's own purple is missing | Denial 0.7.12 starts with `accentSource: custom` and `customAccentColor: #6B3F73` (`shell_settings.dart:343` in its SDK, the same in the installed build kit). Its Settings offers six presets and none of them is that purple. The nearest, Lavender `#D0BCFF`, looks pink. | "Purple (default)" `#6B3F73` is the first swatch, with "Default" under it, and the first colour in Appearance. The six presets keep their values and order. No other colour was added. | Window test `a_click_brings_denials_purple_back`. |
| About says phone on a PC | The titles are fixed text in the catalog, written for a phone. | `wording.rs` holds 25 phrases that name the phone and what a PC says instead, in English and Chinese, for titles, rows, dialogs and search. The icon of About is a computer. The phone's words are unchanged. | Unit tests: no PC phrase says phone, and no catalog text that a PC shows is left out. Window test: "about pc" finds the page on a PC, "about phone" on a phone. |

### The other "gamma"

The colour page of a display (Shadows, Midtones and Highlights wheels, temperature, saturation, presets) was tried with real pointer events in the same isolated session: every control moved and sent its value. It was not what failed. Its effect on a real screen was not observed.

### Settings a PC no longer shows

They act on phone hardware or on the phone shell only: Phone shade, Resize apps above the keyboard, Vibration, Vibration strength, Keyboard vibration and Swipe typing vibration. The Phone and Messages default apps show on a PC only when it has a modem. Nothing is removed from the settings document, and a phone shows them all.

### Tried with real pointer events

An isolated compositor and home folder, a simulated document service holding a copy of a settings document, and pointer events sent through the compositor. The release binary was built from these sources in a clean clone.

| Step | Revision 5 binary | Revision 6 binary |
|---|---|---|
| Click "+" or Custom on the Quick page | The picker does not stay open | The picker opens and stays; a click outside closes it |
| Drag in the colour field and on the hue strip | Not reachable from the Quick page | The chosen colour follows the pointer |
| Apply | Not reachable from the Quick page | The service receives that exact colour and the app takes it at once |
| Click the first swatch | Not present | The service receives `#6B3F73` and the swatch is ringed |
| Open About on a PC | "About phone" | "About PC", a monitor icon and "This PC" |
| Open About with the phone profile | Not repeated | "About phone" and "This phone" |

The picker behind the accent row on the Style page already worked in revision 5. So did the display Colour page: its preset, temperature, saturation and three wheels all sent their values. Its source, `settings/color.rs`, is unchanged in revision 6 and was not clicked through again. The fault was in the accent picker, not in display gamma.

Search text was not typed in this session; a window test covers it. If the pointer rests on "+" after the click, that button's tooltip covers part of the hue strip until the pointer moves.

### What the shell draws

Checked with the SDK of the installed 0.7.12 build kit, copied to a scratch folder, and the lock-matched Flutter tester. A settings document with an accent went in as the compositor sends it, and one of the shell's own sliders was painted. Without a document it is `#6B3F73`. After each of five colours (`#00FF2F`, `#A8C7FA`, `#D0BCFF`, `#123456`, `#6B3F73`) the painted pixel had exactly that colour. This does not cover the whole path in a running session: the document service there was a simulated one.

### Not tried in revision 6

A live Denial session, a real phone, and colour changes on a real screen. None of the user's settings was changed.

## Revision 5: live test changes

| Request | Cause or change | Evidence |
| --- | --- | --- |
| The wheel does not scroll | The Quick page's scroll area on a wide window sat in a box that was not a flex container. It grew to the height of its content, so it had nothing to scroll and the window cut it off. The box is now a flex column in `app/src/settings.rs`. Only Quick on a wide window had this fault. | `window_tests.rs` sends wheel and touchpad events to a laid-out window, down and back up, and checks that the offset moves, for the wide panes beside the rail, the narrow screens and the phone screens. Renders `pc-scrolled-1000x698.png` and `pc-scrolled-800x480.png` show Quick at its end. |
| Any accent colour | Custom used to open a hex-only text dialog. `settings/accent.rs` is now the one picker for the Custom tile, the seventh swatch and the Custom accent colour row in Appearance. Presets stay. Apply makes one write of source and colour together. | Tests: dragging, typing and cancelling; Apply writes once and a refused write keeps the card and draft. Renders `picker-*.png`, `pc-free-accent.png`. |
| A visible Plugins section | The page was there, one level down in Advanced on a PC and in System on a phone. It now has a rail item between Services and Advanced. | Test: the item opens the page directly. See the comparison below. |
| Settings opens the new app | `tools/install` writes a user-level entry for `org.denialwm.Settings.desktop`; `tools/uninstall` undoes it. | See Callers and Install below. |
| Denial mark in the PC title bar | `brand_mark` in `settings/desktop.rs` draws the unmodified SVGs with `img()`: 27 px and an 8 px gap, or 19 and 5 px at widths up to 440. | Compared with the same SVG drawn by librsvg, the mean difference per channel is at most 0.23%, and the largest, 7.5%, is on antialiased edges. Renders `pc-dark.png`, `pc-light.png`, `pc-440-*.png`. |
| Width | The Plugins page and the option pages use up to 960 px, as in Denial's Settings. Other pages keep 600. | Renders at window widths 1000 and 1700. |

### Plugins compared with Denial's Settings

`plugins.rs` and `settings/plugins.rs` are byte-identical to denial-apps 1a91d9e, checked with `cmp`. So were `catalog.rs` and `words.rs` in revision 5. In revision 6 `catalog.rs` gained the default purple (two lines and a comment) and `words.rs` the Chinese for the new words; nothing in either was removed or reworded. Both apps were also drawn off screen from the same isolated state, with the real plugin manager and its default plugins.

| Item, in page order | Same | How it was compared |
| --- | --- | --- |
| State: no answer from Denial, last change failed, Details | ✓ | Pixels |
| Apply, Undo, Standard desktop | ✓ | Pixels, in their disabled state; actions by identical source |
| Work in progress, Switch now, Put away, log | ✓ | Identical source; not drawn |
| Setup row, Before you apply | ✓ | Identical source; not drawn |
| Plugin settings rows | ✓ | Pixels |
| Option page: switch, slider, choice, text | ✓ | Pixels |
| Option page: subpages and their switch | ✓ | Same source lines; not drawn |
| Your desktop is built from, Included automatically, From the community, More plugins, Recent activity | ✓ | Pixels for the sections present in that state; identical source for the rest |
| Dialogs: Add a plugin, Which plugin? | ✓ | Identical source; not drawn |
| When the entry is shown | ✓ | Same catalog rule, also used for the rail |

At the same width the Plugins page has no differing pixel. The option page and the phone page differ by at most 2 of 255 in a channel. The phone page sits 48 px lower, under the title bar of this app.

What is not the same: on a PC the page is reached from the rail and sits under this app's title bar, with its Pin page button and the title "Plugins". `settings/plugin_options.rs` differs from stock in three places outside the page: `take_plugin_pages` is visible to the rest of the module, option descriptions are also read on Home, in search and in a wide window (the rail and search need them), and `search_plugin_pages` was added. The slider lines are the stock ones again; an earlier revision had changed them. A test drags a plugin slider in a laid-out window: it previews while held, saves once on release and stays there. This was not repeated in a live session.

### Callers

| Caller | Route | `tools/install` | `tools/install --shell`, after a login |
| --- | --- | --- | --- |
| App launchers, dock, home icon, `gio launch` | Desktop entry | New app | New app |
| Quick settings, open settings button | Desktop entry | New app | New app |
| Plugins that launch the entry, Nook Bar among them | Desktop entry | New app | New app |
| Notification, open app | Desktop entry | New app | New app |
| Plugin rebuild notification | Reads `Exec=` of the user entry first and adds `plugins` | New app, Plugins page | New app, Plugins page |
| Shell panel button and shortcut | Binary | Stock | New app |
| Flex Bar battery, any plugin that calls `openPowerSettings()` | Binary | Stock | New app, Power page |
| Power, app information (`app:<id>`) | Binary | Stock | New app, on that page |
| Quick settings long presses: Wi-Fi, Bluetooth, mobile, display | Binary | Stock | New app, on that page |
| Wi-Fi, Bluetooth, display and volume details | Binary | Stock | New app, on that page |
| `org.denialwm.Welcome.desktop` | Own entry | Stock | Stock |
| First-run Welcome of the session | Binary with `--welcome` | Stock | Stock: the new app hands over to `denial-settings` |
| `/usr/bin/denial-settings`, `/usr/lib/denial-apps/settings`, D-Bus `org.denialwm.Settings` | Fixed | Stock | Stock |

The routes come from reading the 0.7.12 sources and scripts. None was exercised in a live session. A search of the installed 0.7.12 programs and entries found no caller of the fixed path or of the D-Bus name besides stock Settings itself and the Welcome entry, so what is left is a command that a person types. Changing that would need the system files.

### Install

`tools/` and the plugin are unchanged since revision 5, and these checks were not repeated with the revision 6 binary. In revision 5 they were made on isolated home folders from a clean clone, with the release binary that `tools/build-app … release` built in that clone. They installed nothing outside those folders.

- `tools/install`: the entry is valid, desktop lookup returns the new app instead of stock, the entry names no path of the clone, and installing twice changes nothing. `--keep-stock` leaves stock alone.
- `tools/uninstall`: no file is left and lookup returns stock. An entry of the user's own comes back byte for byte, and pins stay unless `--purge` is given.
- `--shell`: one guarded line in the login file. It ran through SDDM's own login script and the line of `denial-session` that chooses the program, for fish, bash, zsh and sh, each with five starting states of the login file: 164 checks passed, none failed. A login file without a final newline keeps one after uninstall; its text does not change.
- After `tools/uninstall` in a session that still names the app, a link to stock stays in its place, so the shell's buttons work until the next login. Running `tools/uninstall` again after that login removes it.
- The release binary with `--welcome` starts the `denial-settings` found on PATH with the same arguments. On a private bus, a second start passed `wifi`, `power`, `plugins` and no page to the running instance.

Not checked: the shell's buttons after a real login, and focus when a second start raises the window. A release binary holds build paths of the computer that built it, so publish the source, or build a binary for release elsewhere.

### Window tests and build

`tools/build-app … verify` passed for revision 6: 115 unit tests passed, none failed and 26 were ignored. Ten of the ignored tests are the window tests, which `verify` then runs on their own: 10 passed. The other 16 need live hardware, network or services. `app/Cargo.lock` gained 59 packages for GPUI's test support, used only in tests; no existing version changed.

The renders are drawn off screen. They lack the compositor, so transparent parts look black or grey.

## Earlier evidence

Target: Denial 0.7.12, with the locked denial-apps and GPUI revisions in README.md. The app and the window-rule plugin are in this directory.

| Area | Evidence |
| --- | --- |
| Legacy coverage | `app/src/catalog.rs` differs from the pinned baseline only by the default purple. The 36 pages and 209 declared controls keep their IDs, availability checks and renderers. The inherited device and service workflows have their original implementations. |
| Desktop UI | `app/src/settings/desktop.rs` contains the Quick hero, cards, preview tiles, rail, scope labels and presentation preferences. Its direct settings calls use the same choice handlers as the detailed pages. Each preview tile has its picture above its label: the system bar is drawn on its own edge, inside the picture, so it stays visible on the selected tile, and Glass, Blur and Solid each have their own pane. Quick follows the approved PC preview: a hero with rounded corners, then Accent source beside Surfaces and Bar position beside Display and windows. The two cards of a pair stack when their column is under 640 pixels. Accent keeps every option: Custom (with the picker), Wallpaper, Denial's purple and the six presets, now swatches with their names as tooltip and accessible label. Rail buttons have no fill except the active one and a hover tint; collapsed, they show the icon with the name as a tooltip. Below 800 pixels, where the rail gives way to one pane, the same cards now sit stacked above the page list; before, a narrow PC window had no Quick controls. Pinned settings and Recently changed stay on the wide Quick page and in Advanced. The PC title bar (badge, drag, Close) shows at every width; below 800 pixels the pin becomes an icon and search moves to the home screen. |
| Phone UI | `app/src/settings/phone_home.rs` implements the approved phone preview: the Phone view badge, search, Quick settings, Wallpaper & style with Open appearance, Common controls (Surfaces, Do not disturb) and Phone settings (Mobile network, Display, Sound). Rows of the phone alone carry a Phone badge. Mobile network shows only where the catalog finds a modem. Browse settings groups all pages; a test checks that each catalog page is in exactly one group. |
| PC or phone | `DENIAL_SHELL_PROFILE` (`mobile` or `desktop`) is the signal, not width. `packaging/arch/denial-session` validates and exports it and `compositor/src/bin/deniald/session_activation.rs` keeps it in the activation environment. Limits: it names the session and not the output, so a phone's docked monitor still says Phone view, and a process outside the session environment counts as a PC. |
| Document writes | `app/src/denial.rs` reads revisions, preserves unrelated keys, retries conflicts and listens for committed updates. `app/src/settings/bound.rs` shows an edit at once and sends edits one at a time. `app/src/settings/edits.rs` lays unanswered edits over the last confirmed document, so an older streamed document does not pull a control back, and a refused edit removes only itself while later edits stay. Six unit tests cover the immediate toggle without a jump, fast clicks, refusal with other edits in flight, a held slider and a restarted service. Edits still queued when the window closes are sent before the program ends; if Denial does not answer, it ends after 5 seconds. A window opened again during that wait keeps the program running (see Activation). For this `app/src/main.rs` sets GPUI's explicit quit mode, because GPUI otherwise ends the program with its last window; the existing waits for plugin and wallpaper work depend on it too. Three unit tests cover this: queued edits reach a slow fake service, a silent service does not hold the program, and other work keeps no limit. A scratch-only test, not part of this tree, closed the real Settings view with three edits queued: all three arrived, and none did with GPUI's default quit mode. Eligible history labels are recorded after service success; an edit answered after the window closed gets none. Other specialist workflows retain their original error and rollback behavior. |
| Window placement | `plugin/lib/denial_desktop_settings.dart` targets only the new app ID. The pinned compositor's `wayland_frontend/window_rules.rs:102` skips rules on a phone and `:182` clamps rule size to its output. GPUI's Wayland window code sends a native move request from the app's title bar. |
| Activation | A private D-Bus test proved second-instance forwarding of a page and activation token. One task in `app/src/main.rs` (`run_windows`) owns the window for the whole run. If Settings is started again after its window closed, while plugin, wallpaper or settings work still holds the process, that request opens a new window on the page asked for, and the work goes on. When the work ends, the app first refuses new requests, still serves one that had already arrived, and then quits. A start that is refused takes the D-Bus name itself, trying for up to 2 seconds. Unit tests cover a request during the wait, one that arrives as the wait ends, and the refusal. A scratch-only test, not part of this tree, ran the real `run_windows` with GPUI's test platform and a real private bus: the window reopened three times on the page asked for, once 6 seconds after closing; work that ended behind a reopened window did not close it; a request sent as the window closed was not lost; and a start after the end was refused at once. Actual focus depends on the compositor honoring the token. |
| Glass and Blur | A native app unit test checks transparent versus opaque backing and independent panel opacity from the existing material settings. This test does not render the compositor's sampled scene. |
| Native build and unit tests | Executable linked successfully. Test counts are under Window tests and build. Ignored tests include live hardware, network and service operations. The build emitted unused inherited Welcome symbols and upstream warnings for an old GPUI image constant and an unused NetworkManager constant. |
| Rendered screens | A scratch-only test, not part of this tree, drew the real app off screen with GPUI's headless renderer and a sample settings document. The phone view was drawn at 378 × 645, 320 × 640, 378 × 1900 and 860 × 400, and the PC view at 1000, 860 (collapsed rail), 800, 600 and 360 pixels wide. The PC Quick page was drawn with the Top, Bottom, Left and Right bar and with Glass, Blur and Solid selected, and its tiles and rail were compared with the approved PC preview. The phone home, a group, a page and the Surfaces picker were compared with the approved preview, and the title bar with Close is there at every size. Mobile network was not drawn, since the test machine has no modem. The colours come from the live theme, so they differ from the mockup. At 378 pixels and below the inherited Appearance control on the Display page clips its No preference label; that control is unchanged from the baseline. This does not show the compositor's Glass, Blur or dragging. |
| Plugin analysis and unit test | Analysis reported no issues against the target kit. The rule serialization test passed using the existing Denial debug tester with hardware Vulkan drivers disabled and Impeller enabled. The release kit lacks `flutter_tester`, and the stock tester cannot compile the Denial-specific Flutter framework. |
| Plugin discovery | The first install attempt failed with `contains no resolved @Plugin contribution library`: the plugin library had `@Provides` but not the `@Plugin()` library annotation that discovery looks for, and analysis and the unit test do not check that. The annotation is there now. The pubspec also drops an `id` key that the manager does not read and names Flutter 3.50.3, the build kit's version. The installed `denial-plugins` 0.7.12 checked it with its `plan` command, which resolves, discovers and generates the shell but neither compiles nor activates it, on a separate `--state` folder and home with a ten-plugin selection. The old package failed there with the same message; the fixed one exits 0 with status `planned`, its window rules are in the generated shell beside those of Floating apps, and analysis of that shell reports no issues. The release compile and activation were not run. |
| Source validation | Launcher accepted by `desktop-file-validate`. |

Differences from the approved PC mockup that GPUI imposes: it has two-stop linear gradients only, so there are no radial or layered gradients; it has no inset shadows; it cannot blur what lies behind a panel inside the same window, so the Theme panel over the hero is a translucent fill (Glass and Blur of the window itself come from the compositor); and it clips children to rectangles, so each hero layer rounds its own corners, which looks the same.

References read before edits include end-4's `dots/.config/quickshell/ii/settings.qml` and minflair's `config/quickshell/Modules/Settings/Settings.qml` for window structure and navigation. For the cards and rail they also include end-4's `NavigationRailButton.qml`, `ContentSection.qml` and `QuickConfig.qml`, and minflair's `SettingsSidebar.qml`, `SidebarNavRow.qml`, `SidebarNavItem.qml` and `BarSettings.qml`. For revision 6 they include end-4's `settings.qml` and `WChoiceButton.qml` and minflair's `ColorVariantPicker.qml`, `ThemedSlider.qml`, `PersonalizationSettings.qml` and `SystemInfo.qml`. They were read for layout and behavior; nothing was copied. For the window rule they include minflair's `config/hypr/windowrules.lua`. The project mockup and legacy inventory informed the new UI. PROVENANCE.md records source and license references.

Session verification still covers the actual Glass and Blur effect, contrast, centering and exclusion from tiling, pointer drag, window focus, monitor and dock changes, phone rotation and keyboard, real service writes, and display rollback. The device profile was not observed on a real phone session. Callers are listed under Revision 5. A plugin change that goes on after the window closes, Switch now, Undo, Standard desktop, and adding a plugin by folder or Git link were not run in a session.
