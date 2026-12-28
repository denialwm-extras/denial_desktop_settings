mod about;
mod apps;
mod battery;
mod bluetooth;
mod catalog;
mod clock;
mod color;
mod countries;
mod country;
mod cursor_theme;
mod denial;
mod developer;
mod diagnostics;
mod droidloom;
mod fingerprint;
mod glibc;
mod instance;
mod language;
mod light_sensor;
mod lights;
mod location;
mod lock;
mod mobile;
mod name;
mod plugins;
mod presence;
mod props;
mod push;
mod settings;
mod tones;
mod values;
mod wallhaven;
mod wallpaper;
mod weather;
mod welcome;
mod wifi;
mod wording;
mod words;

use std::os::unix::process::CommandExt;
use std::time::Duration;

use async_channel::Receiver;
use futures_lite::future;
use gpui::{
    App, AsyncApp, Bounds, Context, Focusable, KeyBinding, QuitMode, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowOptions, prelude::*, px, size,
};
use gpui_platform::application;
use zbus::fdo::RequestNameFlags;

use crate::instance::{InstanceProxy, Open, Opener};
use crate::settings::{Back, NextSection, PreviousSection, Settings};

/// Denial's own Settings, found on PATH.
const STOCK: &str = "denial-settings";

fn main() {
    // Two malloc arenas, before any thread starts. glibc gives each of
    // Settings' two dozen threads an arena of its own, and where the kernel
    // backs memory with huge pages each arena holds 2 MiB: on the phones
    // that was half of Settings' memory.
    // SAFETY: mallopt only sets an allocator parameter.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
    diagnostics::init();
    log::info!("starting Settings");
    denial_look::words::register_chinese(words::CHINESE);
    let Start {
        page,
        welcome,
        autostart,
    } = Start::read(std::env::args().skip(1));
    // Welcome is in Denial's own Settings. DENIAL_SETTINGS_BINARY can name
    // this app, and Denial then asks it for Welcome: that one takes its place.
    if welcome {
        let error = std::process::Command::new(STOCK)
            .args(std::env::args_os().skip(1))
            .exec();
        return eprintln!("settings: starting Welcome with {STOCK}: {error}");
    }
    if autostart {
        return;
    }
    let name = instance::NAME;
    let (opener, opens) = async_channel::unbounded();
    let asked = page.unwrap_or_default();
    let mut tries = 0;
    // The bus name is held for as long as this connection lives.
    let bus = loop {
        match future::block_on(claim(name, opener.clone())) {
            Ok(bus) => break Some(bus),
            Err(zbus::Error::NameTaken) => {}
            Err(error) => {
                eprintln!("settings: session bus: {error}");
                break None;
            }
        }
        match future::block_on(forward(name, &asked)) {
            Ok(()) => return,
            // The one that runs is just ending: this start takes its place.
            Err(_) if tries < 40 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                return eprintln!("settings: opening in the running Settings: {error}");
            }
        }
    };
    application()
        .with_assets(denial_look_gpui::Assets)
        .run(move |cx: &mut App| {
            denial_look_gpui::zoom_app(denial_look::Surface::Window);
            denial_look_gpui::input::bind_keys(cx);
            // Denial's Back gesture arrives as KEY_BACK, which GPUI names `back`.
            cx.bind_keys([
                KeyBinding::new("back", Back, None),
                KeyBinding::new("escape", Back, None),
                KeyBinding::new("ctrl-pageup", PreviousSection, Some("Settings")),
                KeyBinding::new("ctrl-pagedown", NextSection, Some("Settings")),
                KeyBinding::new("ctrl-tab", NextSection, Some("Settings")),
                KeyBinding::new("ctrl-shift-tab", PreviousSection, Some("Settings")),
            ]);
            run_windows(asked, bus, opens, working, cx);
            cx.activate(true);
        });
}

/// What Settings started that has no time limit.
fn working() -> bool {
    plugins::working() || denial_wallpaper::working()
}

/// Opens the window on the page `asked`, and answers what comes from other
/// starts on `opens` until the program ends.
///
/// A plugin request, a wallpaper or a change Settings started on goes on
/// after its window closes: the program ends once it has. Left to itself,
/// GPUI would end it with the last window. Asked for meanwhile, the window
/// opens again, since the bus name is still held here.
fn run_windows(
    asked: String,
    bus: Option<zbus::Connection>,
    opens: Receiver<Open>,
    working: fn() -> bool,
    cx: &mut App,
) {
    cx.set_quit_mode(QuitMode::Explicit);
    let (closing, closed) = async_channel::unbounded();
    cx.on_window_closed(move |_, id| {
        let _ = closing.try_send(id);
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut asked = (asked, String::new());
        'open: loop {
            match open_window(&asked, bus.clone(), cx).await {
                Ok(window) => {
                    let id = window.window_id();
                    // Looked at first: a request never goes to a window that
                    // has just closed.
                    let gone = async || while closed.recv().await.is_ok_and(|gone| gone != id) {};
                    while let Some(next) = before(&opens, gone()).await {
                        if window
                            .update(cx, |view, window, cx| show(view, &next, window, cx))
                            .is_err()
                        {
                            asked = next;
                            continue 'open;
                        }
                    }
                }
                Err(error) => log::error!("Could not open the Settings window: {error}"),
            }
            // Dropped when a window opens again: the next close waits anew.
            let timer = cx.background_executor().clone();
            let done = settings::finish(working, async |time| timer.timer(time).await);
            if let Some(next) = before(&opens, done).await {
                asked = next;
                continue;
            }
            // From here a start is refused, and takes the name once it is
            // free; one that came just before still gets its window.
            opens.close();
            match opens.try_recv() {
                Ok(next) => asked = next,
                Err(_) => break,
            }
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// The next request on `opens`, or None when `over` comes first.
async fn before(opens: &Receiver<Open>, over: impl Future<Output = ()>) -> Option<Open> {
    let over = async {
        over.await;
        None
    };
    let next = async {
        match opens.recv().await {
            Ok(open) => Some(open),
            // Nobody can ask any more.
            Err(_) => future::pending().await,
        }
    };
    future::or(over, next).await
}

async fn open_window(
    asked: &Open,
    bus: Option<zbus::Connection>,
    cx: &mut AsyncApp,
) -> gpui::Result<WindowHandle<Settings>> {
    let page = Some(asked.0.clone()).filter(|page| !page.is_empty());
    let opening = cx.update(|cx| {
        let (width, height) = cx
            .primary_display()
            .map_or((px(1000.), px(698.)), |display| {
                let area = display.visible_bounds().size;
                (area.width.min(px(1000.)), area.height.min(px(698.)))
            });
        let bounds = Bounds::centered(None, size(width, height), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: Some(TitlebarOptions {
                    title: Some("Desktop Settings for Denial".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                app_id: Some(instance::NAME.into()),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Settings::new(page, false, bus, window, cx)),
        )
    });
    let window = opening.await?;
    log::info!("Settings window opened");
    window.update(cx, |view, window, cx| {
        window.focus(&view.focus_handle(cx), cx);
        if !asked.1.is_empty() {
            window.activate_window_with_token(asked.1.clone());
        }
    })?;
    Ok(window)
}

/// Shows what another start asked for in the window that is open.
fn show(view: &mut Settings, asked: &Open, window: &mut Window, cx: &mut Context<Settings>) {
    let (page, token) = asked;
    if !page.is_empty() {
        view.show_page(page, window, cx);
    }
    if token.is_empty() {
        window.activate_window();
    } else {
        window.activate_window_with_token(token.clone());
    }
}

/// How this start was asked for.
#[derive(Debug, Default, Eq, PartialEq)]
struct Start {
    /// `settings <page>` or `--page=<page>` opens on that page.
    page: Option<String>,
    /// `--welcome`: the first-start tour, not Settings.
    welcome: bool,
    /// `--autostart`: Denial started it, nobody asked for it.
    autostart: bool,
}

impl Start {
    fn read(arguments: impl Iterator<Item = String>) -> Self {
        let mut start = Self::default();
        for argument in arguments {
            match argument.as_str() {
                "--welcome" => start.welcome = true,
                "--autostart" => start.autostart = true,
                _ => match argument.strip_prefix("--page=") {
                    Some(page) => start.page = Some(page.to_owned()),
                    None if !argument.starts_with('-') => start.page = Some(argument),
                    None => eprintln!("settings: unknown option {argument}"),
                },
            }
        }
        start
    }
}

/// Serves `Opener` and takes the bus name `name`, or fails with NameTaken
/// while another one runs.
async fn claim(
    name: &'static str,
    opener: async_channel::Sender<Open>,
) -> zbus::Result<zbus::Connection> {
    let bus = zbus::connection::Builder::session()?
        .serve_at(instance::PATH, Opener(opener))?
        .build()
        .await?;
    // Not queued behind the running Settings: refused at once.
    bus.request_name_with_flags(name, RequestNameFlags::DoNotQueue.into())
        .await?;
    Ok(bus)
}

/// Hands `page` and this start's activation token to the one that runs
/// under `name`; fails when that one is ending.
async fn forward(name: &'static str, page: &str) -> zbus::Result<()> {
    let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
    let bus = zbus::Connection::session().await?;
    InstanceProxy::builder(&bus)
        .destination(name)?
        .build()
        .await?
        .open(page, &token)
        .await
}

#[cfg(test)]
mod tests {
    use super::Start;

    fn read(arguments: &[&str]) -> Start {
        Start::read(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn a_page_is_named_bare_or_as_an_option() {
        assert_eq!(read(&["wifi"]).page.as_deref(), Some("wifi"));
        assert_eq!(read(&["--page=power"]).page.as_deref(), Some("power"));
        assert_eq!(read(&[]), Start::default());
    }

    #[test]
    fn second_launch_forwards_page_and_activation_token() {
        use super::{InstanceProxy, claim, instance};

        futures_lite::future::block_on(async {
            let (sender, opens) = async_channel::unbounded();
            let _primary = claim(instance::NAME, sender.clone()).await.unwrap();
            assert!(matches!(
                claim(instance::NAME, sender).await,
                Err(zbus::Error::NameTaken)
            ));
            let client = zbus::Connection::session().await.unwrap();
            InstanceProxy::new(&client)
                .await
                .unwrap()
                .open("wifi", "test-token")
                .await
                .unwrap();
            assert_eq!(
                opens.try_recv().unwrap(),
                ("wifi".into(), "test-token".into())
            );
            // Once Settings is ending, a start is told so and tries for the
            // name itself.
            opens.close();
            assert!(super::forward(instance::NAME, "wifi").await.is_err());
        });
    }

    #[test]
    fn a_request_is_taken_while_waiting_and_kept_when_the_wait_ends() {
        use super::before;
        use futures_lite::future::{block_on, pending, ready};

        let (sender, opens) = async_channel::unbounded();
        let wifi = ("wifi".to_owned(), String::new());
        sender.try_send(wifi.clone()).unwrap();
        // Over at once: the request stays for whoever looks next.
        assert_eq!(block_on(before(&opens, ready(()))), None);
        assert_eq!(block_on(before(&opens, pending())), Some(wifi));
        // Without a session bus nobody asks, and the wait still ends.
        drop(sender);
        assert_eq!(block_on(before(&opens, ready(()))), None);
    }

    #[test]
    fn welcome_and_autostart_are_options() {
        let start = read(&["--welcome", "--autostart"]);
        assert!(start.welcome && start.autostart && start.page.is_none());
        assert!(!read(&["--welcome"]).autostart);
    }
}
