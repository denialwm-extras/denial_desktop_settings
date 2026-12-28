//! What only a laid-out window shows: that the mouse wheel moves every pane
//! longer than the window, the way through the rail, and the accent picker.
//! `tools/build-app` runs this in a private session: a window reads settings
//! and services as it opens.

use std::time::Duration;

use gpui::{
    AnyWindowHandle, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, TestAppContext,
    WindowHandle, point, px, size,
};
use serde_json::json;

use super::desktop::Category;
use super::phone_home::{Device, PHONE_GROUPS};
use super::*;

impl Settings {
    /// What scrolls on the screen shown, by name.
    fn live_scrolls(&mut self) -> Vec<(&'static str, ScrollHandle)> {
        let mut live = vec![("content", self.scroll(&self.screen.clone()))];
        if self.wide {
            live.push(("rail", self.scrolls[RAIL].clone()));
            if self.desktop.category.lists() {
                live.push(("sidebar", self.scrolls[SIDEBAR].clone()));
            }
        }
        live
    }
}

fn frame(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .unwrap();
}

/// Shows a screen without its entrance.
fn settle(cx: &mut TestAppContext, view: WindowHandle<Settings>) {
    view.update(cx, |view, _, _| {
        view.arrival.leaving = None;
        view.arrival.launch = false;
    })
    .unwrap();
    // The bar beside a pane follows the last layout.
    frame(cx, view.into());
    frame(cx, view.into());
}

fn wheel(cx: &mut TestAppContext, window: AnyWindowHandle, at: (f32, f32), lines: f32) {
    scroll(cx, window, at, ScrollDelta::Lines(point(0., lines)));
}

/// A touchpad reports pixels where a wheel reports lines.
fn touchpad(cx: &mut TestAppContext, window: AnyWindowHandle, at: (f32, f32), pixels: f32) {
    scroll(
        cx,
        window,
        at,
        ScrollDelta::Pixels(point(px(0.), px(pixels))),
    );
}

fn scroll(cx: &mut TestAppContext, window: AnyWindowHandle, at: (f32, f32), delta: ScrollDelta) {
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::Scroll(ScrollEvent {
                position: point(px(at.0), px(at.1)),
                delta,
                ..ScrollEvent::default()
            }),
            cx,
        );
    })
    .unwrap();
    frame(cx, window);
}

/// Turns the wheel over the middle of the pane `handle` follows: it ends
/// inside the window, moves when it has more than it shows, and reaches its
/// end. Whether it had more.
fn turns(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    handle: &ScrollHandle,
    height: f32,
    what: &str,
    wrong: &mut Vec<String>,
) -> bool {
    let bounds = handle.bounds();
    let over = f32::from(handle.max_offset().y);
    let bottom = f32::from(bounds.bottom());
    if bottom > height + 0.5 {
        wrong.push(format!("{what}: ends at {bottom}, below the window"));
        return true;
    }
    if over <= 0.5 {
        return false;
    }
    let middle = bounds.center();
    let at = (f32::from(middle.x), f32::from(middle.y));
    wheel(cx, window, at, -3.);
    let moved = f32::from(handle.offset().y);
    if moved >= 0. {
        wrong.push(format!("{what}: the wheel does not move it"));
        return true;
    }
    wheel(cx, window, at, -1000.);
    let end = f32::from(handle.offset().y);
    let over = f32::from(handle.max_offset().y);
    if (end + over).abs() > 1. {
        wrong.push(format!("{what}: stops at {end} of {over}"));
    }
    wheel(cx, window, at, 1000.);
    if f32::from(handle.offset().y) != 0. {
        wrong.push(format!("{what}: does not come back"));
    }
    touchpad(cx, window, at, -20.);
    if f32::from(handle.offset().y) >= 0. {
        wrong.push(format!("{what}: the touchpad does not move it"));
    }
    touchpad(cx, window, at, 20.);
    if f32::from(handle.offset().y) != 0. {
        wrong.push(format!("{what}: the touchpad does not bring it back"));
    }
    true
}

/// A window on a Denial that answers, and never on this machine's.
fn opened(
    cx: &mut TestAppContext,
    device: Device,
    (width, height): (f32, f32),
) -> WindowHandle<Settings> {
    // A running plugin has options: Plugins shows without a manager too.
    catalog::set_plugin_pages(true);
    let view = cx
        .open_headless_window(size(px(width), px(height)), |window, cx| {
            cx.new(|cx| {
                let mut view = Settings::new(None, false, None, window, cx);
                view.device = device;
                crate::wording::set_pc(device == Device::Pc);
                view
            })
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(50));
    cx.run_until_parked();
    view.update(cx, |view, _, cx| {
        view.denial.edits.follow(Some(crate::denial::Snapshot {
            revision: 1,
            document: json!({"appearance": {}, "layout": {}}),
        }));
        view.denial.read = true;
        view.show_document(cx);
    })
    .unwrap();
    view
}

fn app() -> TestAppContext {
    let cx = TestAppContext::builder().build();
    cx.executor().allow_parking();
    cx
}

fn every_pane_turns(windows: &[(Device, f32, f32)], least: usize) {
    let mut cx = app();
    cx.update(denial_look_gpui::input::bind_keys);
    let mut wrong = Vec::new();
    let mut scrolled = 0;
    for &(device, width, height) in windows {
        let view = opened(&mut cx, device, (width, height));
        let window: AnyWindowHandle = view.into();
        let wide = device.two_panes(width);
        let mut check = |cx: &mut TestAppContext, what: String| {
            settle(cx, view);
            let handles = view.update(cx, |view, _, _| view.live_scrolls()).unwrap();
            for (name, handle) in handles {
                let what = format!("{device:?} {width}x{height} {what}, {name}");
                scrolled += usize::from(turns(cx, window, &handle, height, &what, &mut wrong));
            }
        };
        if wide {
            for category in Category::offered().collect::<Vec<_>>() {
                view.update(&mut cx, |view, window, cx| {
                    view.select_section(category, window, cx)
                })
                .unwrap();
                check(&mut cx, format!("{category:?}"));
            }
        } else {
            view.update(&mut cx, |view, window, cx| {
                view.open(Screen::Home, window, cx)
            })
            .unwrap();
            check(&mut cx, "home".into());
            if device == Device::Phone {
                for group in PHONE_GROUPS {
                    view.update(&mut cx, |view, window, cx| {
                        view.open(Screen::Group(group), window, cx)
                    })
                    .unwrap();
                    check(&mut cx, group.title.into());
                }
            }
        }
        for page in catalog::listed().collect::<Vec<_>>() {
            view.update(&mut cx, |view, window, cx| {
                view.open(Screen::Page(page), window, cx)
            })
            .unwrap();
            check(&mut cx, page.title.into());
        }
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Enough of them were longer than their window for this to say much.
    assert!(
        scrolled >= least,
        "only {scrolled} panes had more than they show"
    );
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_wheel_moves_every_pane_beside_the_rail() {
    every_pane_turns(
        &[
            (Device::Pc, 1400., 800.),
            (Device::Pc, 1000., 698.),
            (Device::Pc, 860., 560.),
            (Device::Pc, 800., 480.),
        ],
        30,
    );
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_wheel_moves_every_narrow_screen() {
    every_pane_turns(&[(Device::Pc, 600., 620.), (Device::Pc, 360., 640.)], 20);
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_wheel_moves_every_phone_screen() {
    every_pane_turns(
        &[(Device::Phone, 378., 645.), (Device::Phone, 800., 500.)],
        20,
    );
}

fn send(cx: &mut TestAppContext, window: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(window, |_, window, cx| window.dispatch_event(event, cx))
        .unwrap();
    frame(cx, window);
}

fn key(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    let keystroke = Keystroke::parse(keys).unwrap();
    let down = KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    };
    send(cx, window, PlatformInput::KeyDown(down));
    send(cx, window, PlatformInput::KeyUp(KeyUpEvent { keystroke }));
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, at: (f32, f32)) {
    let position = point(px(at.0), px(at.1));
    let modifiers = Modifiers::default();
    send(
        cx,
        window,
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        }),
    );
    send(
        cx,
        window,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
    );
}

fn drag(cx: &mut TestAppContext, window: AnyWindowHandle, to: (f32, f32)) {
    send(
        cx,
        window,
        PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(to.0), px(to.1)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        }),
    );
}

fn release(cx: &mut TestAppContext, window: AnyWindowHandle, at: (f32, f32)) {
    send(
        cx,
        window,
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(at.0), px(at.1)),
            modifiers: Modifiers::default(),
            click_count: 1,
        }),
    );
}

/// The digits in the picker, or None with none open.
fn digits(cx: &mut TestAppContext, view: WindowHandle<Settings>) -> Option<String> {
    view.update(cx, |view, _, cx| {
        view.picking_accent()
            .then(|| view.output_field.read(cx).text().to_owned())
    })
    .unwrap()
}

fn pick(cx: &mut TestAppContext, view: WindowHandle<Settings>) {
    view.update(cx, |view, window, cx| {
        let row = catalog::find("style.customAccent").unwrap();
        view.act(row, window, cx)
    })
    .unwrap();
    frame(cx, view.into());
}

/// From here on, what the window asks Denial to keep.
fn asked(
    cx: &mut TestAppContext,
    view: WindowHandle<Settings>,
) -> async_channel::Receiver<edits::Sent> {
    view.update(cx, |view, _, _| {
        let (queue, queued) = async_channel::unbounded();
        view.denial.queue = queue;
        queued
    })
    .unwrap()
}

/// The accent that the one change asked for writes.
fn accent_in(queued: &async_channel::Receiver<edits::Sent>) -> serde_json::Value {
    assert_eq!(queued.len(), 1, "one change");
    let mut document = json!({"appearance": {}});
    (queued.try_recv().unwrap().edit)(&mut document);
    document["appearance"].clone()
}

/// The middle of what is drawn as `selector`.
fn middle(cx: &mut TestAppContext, window: AnyWindowHandle, selector: &str) -> (f32, f32) {
    let bounds = cx
        .update_window(window, |_, window, _| window.debug_bounds(selector))
        .unwrap()
        .unwrap_or_else(|| panic!("{selector} is not drawn"));
    let middle = bounds.center();
    (f32::from(middle.x), f32::from(middle.y))
}

/// A press and its release, as a hand makes them.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, selector: &str) {
    let at = middle(cx, window, selector);
    press(cx, window, at);
    release(cx, window, at);
}

fn kept_accent(cx: &mut TestAppContext, view: WindowHandle<Settings>) -> serde_json::Value {
    view.update(cx, |view, _, _| {
        view.denial.document.as_ref().unwrap()["appearance"].clone()
    })
    .unwrap()
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn plugins_is_a_section_that_opens_its_page() {
    let mut cx = app();
    let view = opened(&mut cx, Device::Pc, (1000., 698.));
    let sections: Vec<_> = Category::offered().collect();
    let at = sections
        .iter()
        .position(|&section| section == Category::Plugins)
        .unwrap();
    assert_eq!(sections[at - 1], Category::Services);
    assert_eq!(sections[at + 1], Category::Advanced);
    view.update(&mut cx, |view, window, cx| {
        view.select_section(Category::Plugins, window, cx);
        assert!(view.screen.is_page("plugins"));
        // A plugin's own page keeps the section, and Back has its page.
        view.open(
            Screen::PluginOptions {
                page: "any".into(),
                part: None,
            },
            window,
            cx,
        );
        assert_eq!(view.desktop.category, Category::Plugins);
        view.back(&Back, window, cx);
        assert!(view.screen.is_page("plugins"));
        view.back(&Back, window, cx);
        assert!(view.screen == Screen::Home);
        assert_eq!(view.desktop.category, Category::Quick);
    })
    .unwrap();
    // It goes where stock hides its row.
    catalog::set_plugin_pages(false);
    let shown = Category::offered().any(|section| section == Category::Plugins);
    assert_eq!(shown, crate::plugins::available());
    catalog::set_plugin_pages(true);
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_accent_picker_drags_types_and_cancels() {
    let mut cx = app();
    cx.update(denial_look_gpui::input::bind_keys);
    let (width, height) = (1000., 698.);
    let view = opened(&mut cx, Device::Pc, (width, height));
    let window: AnyWindowHandle = view.into();
    settle(&mut cx, view);
    let before = kept_accent(&mut cx, view);
    pick(&mut cx, view);
    let first = digits(&mut cx, view).unwrap();

    // The field is in the card's upper half, whatever the font.
    let on_field = (width / 2., height / 2. - 60.);
    press(&mut cx, window, on_field);
    let pressed = digits(&mut cx, view).unwrap();
    assert_ne!(pressed, first, "a press moves the handle");
    // Past the corner it stays at the corner: black.
    drag(&mut cx, window, (width - 2., height - 2.));
    assert_eq!(digits(&mut cx, view).unwrap(), "#000000");
    // Up past the other corner: white.
    drag(&mut cx, window, (2., 2.));
    assert_eq!(digits(&mut cx, view).unwrap(), "#FFFFFF");
    release(&mut cx, window, (2., 2.));
    assert!(digits(&mut cx, view).is_some(), "a drag's end is no click");
    drag(&mut cx, window, on_field);
    assert_eq!(digits(&mut cx, view).unwrap(), "#FFFFFF", "it was let go");

    // Tab stays in the card: five stops there and back.
    for keys in ["tab", "shift-tab"] {
        for _ in 0..5 {
            key(&mut cx, window, keys);
        }
    }
    key(&mut cx, window, "shift-down");
    assert_eq!(digits(&mut cx, view).unwrap(), "#E6E6E6", "10% darker");
    key(&mut cx, window, "down");
    assert_eq!(digits(&mut cx, view).unwrap(), "#E3E3E3", "1% darker");

    view.update(&mut cx, |view, _, cx| {
        view.output_field
            .update(cx, |field, cx| field.set_text("6b3f7".to_owned(), cx));
    })
    .unwrap();
    cx.run_until_parked();
    view.update(&mut cx, |view, _, cx| view.apply_accent(cx))
        .unwrap();
    assert_eq!(
        kept_accent(&mut cx, view),
        before,
        "five digits are no colour"
    );

    // The page under the card stays, and scrolls again after Cancel, also
    // from the middle of a drag.
    let page = view
        .update(&mut cx, |view, _, _| view.scroll(&view.screen.clone()))
        .unwrap();
    wheel(&mut cx, window, (width - 60., height / 2.), -3.);
    assert_eq!(f32::from(page.offset().y), 0.);
    press(&mut cx, window, on_field);
    view.update(&mut cx, |view, window, cx| view.dismiss(window, cx))
        .unwrap();
    frame(&mut cx, window);
    release(&mut cx, window, on_field);
    assert_eq!(digits(&mut cx, view), None);
    assert_eq!(kept_accent(&mut cx, view), before, "Cancel writes nothing");
    std::thread::sleep(Duration::from_millis(400));
    frame(&mut cx, window);
    let mut wrong = Vec::new();
    assert!(turns(&mut cx, window, &page, height, "Quick", &mut wrong));
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_accent_picker_applies_once_and_survives_a_refusal() {
    let mut cx = app();
    cx.update(denial_look_gpui::input::bind_keys);
    let view = opened(&mut cx, Device::Phone, (378., 645.));
    let window: AnyWindowHandle = view.into();
    settle(&mut cx, view);
    pick(&mut cx, view);
    view.update(&mut cx, |view, _, cx| {
        view.output_field
            .update(cx, |field, cx| field.set_text("6b3F73".to_owned(), cx));
    })
    .unwrap();
    frame(&mut cx, window);
    view.update(&mut cx, |view, window, cx| {
        let (queue, queued) = async_channel::unbounded();
        view.denial.queue = queue;
        view.apply_accent(cx);
        // Again before the answer: one change, and no way out.
        view.apply_accent(cx);
        view.dismiss(window, cx);
        assert!(view.picking_accent());
        assert_eq!(queued.len(), 1);
        let sent = queued.try_recv().unwrap();
        let mut document = json!({"appearance": {}});
        (sent.edit)(&mut document);
        assert_eq!(
            document["appearance"],
            json!({"accentSource": "custom", "customAccentColor": 0xFF6B_3F73_u32})
        );

        view.denial.edits.answered(sent.id, None);
        view.show_document(cx);
        view.accent_answered(sent.id, Some("Not now"), cx);
        assert!(view.picking_accent(), "a refusal keeps the draft");
        assert_eq!(view.output_field.read(cx).text(), "6b3F73");
        view.apply_accent(cx);
        let sent = queued.try_recv().unwrap();
        view.accent_answered(sent.id, None, cx);
        assert!(!view.picking_accent());
    })
    .unwrap();
}

/// Moving a plugin's slider shows at once and saves nothing; letting go
/// saves once, as stock's does.
#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn a_plugins_slider_saves_when_it_is_let_go() {
    let mut cx = app();
    cx.update(denial_look_gpui::input::bind_keys);
    let (width, height) = (1400., 800.);
    let view = opened(&mut cx, Device::Pc, (width, height));
    let window: AnyWindowHandle = view.into();
    settle(&mut cx, view);
    let queued = view
        .update(&mut cx, |view, window, cx| {
            let (queue, queued) = async_channel::unbounded();
            view.denial.queue = queue;
            view.open(
                Screen::PluginOptions {
                    page: "a.page".into(),
                    part: None,
                },
                window,
                cx,
            );
            queued
        })
        .unwrap();
    settle(&mut cx, view);
    let slider = json!({"id": "a.gap", "label": "Gap", "initial": 0.0, "kind": "slider",
        "min": 0.0, "max": 100.0});
    let rows: Vec<_> = (0..30)
        .map(|index| {
            json!({"id": format!("a.{index}"), "label": "More", "initial": true, "kind": "switch"})
        })
        .collect();
    let rows = [vec![slider], rows].concat();
    view.update(&mut cx, |view, _, cx| {
        let answer = json!({"pages": [{"id": "a.page", "title": "A", "rows": rows}]});
        view.take_plugin_pages(&answer, cx);
    })
    .unwrap();
    settle(&mut cx, view);
    let gap = |cx: &mut TestAppContext| {
        view.update(cx, |view, _, _| {
            let document = view.denial.document.as_ref().unwrap();
            document.to_string().contains("a.gap").then(|| {
                let text = document.to_string();
                let from = text.find("a.gap\":").unwrap() + 7;
                let value = text[from..].split([',', '}']).next().unwrap();
                value.parse::<f64>().unwrap()
            })
        })
        .unwrap()
    };
    let page = view
        .update(&mut cx, |view, _, _| view.scroll(&view.screen.clone()))
        .unwrap();
    let pane = page.bounds();
    let across = f32::from(pane.center().x);
    // Down the pane until the press lands on the slider.
    let mut down = f32::from(pane.top()) + 4.;
    while gap(&mut cx).is_none() {
        assert!(down < height, "no slider in the page");
        press(&mut cx, window, (across, down));
        if gap(&mut cx).is_none() {
            release(&mut cx, window, (across, down));
            down += 6.;
        }
    }
    let first = gap(&mut cx).unwrap();
    drag(&mut cx, window, (across + 80., down));
    let second = gap(&mut cx).unwrap();
    assert!(
        second > first,
        "{first} to {second}: it follows the pointer"
    );
    // Out of the row it still follows, to its end.
    drag(&mut cx, window, (width - 1., down + 200.));
    assert_eq!(gap(&mut cx), Some(100.));
    assert_eq!(f32::from(page.offset().y), 0., "the page stays under it");
    drag(&mut cx, window, (across + 80., down));
    assert!(queued.is_empty(), "nothing is saved while it moves");
    release(&mut cx, window, (across + 80., down));
    assert_eq!(queued.len(), 1, "letting go saves once");
    assert_eq!(
        gap(&mut cx),
        Some(second),
        "and it stays where it was let go"
    );
    let mut document = json!({});
    (queued.try_recv().unwrap().edit)(&mut document);
    assert!(document.to_string().contains(&second.to_string()));
    drag(&mut cx, window, (across, down));
    assert_eq!(gap(&mut cx), Some(second), "it was let go");
    let mut wrong = Vec::new();
    assert!(turns(&mut cx, window, &page, height, "options", &mut wrong));
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Both ways into the picker on the Quick page, clicked: the page under
/// them closes a dialog at a click, and must not close the one it opens.
#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn a_click_on_the_quick_page_opens_the_accent_picker() {
    let mut cx = app();
    cx.update(denial_look_gpui::input::bind_keys);
    for (width, height) in [(1000., 698.), (360., 640.)] {
        for door in ["accent-any", "accent-custom"] {
            let view = opened(&mut cx, Device::Pc, (width, height));
            let window: AnyWindowHandle = view.into();
            view.update(&mut cx, |view, window, cx| {
                view.select_section(Category::Quick, window, cx)
            })
            .unwrap();
            settle(&mut cx, view);
            let at = middle(&mut cx, window, door);
            if at.1 > height - 40. {
                let page = view
                    .update(&mut cx, |view, _, _| view.scroll(&view.screen.clone()))
                    .unwrap();
                let pane = page.bounds().center();
                let over = (f32::from(pane.x), f32::from(pane.y));
                touchpad(&mut cx, window, over, height / 2. - at.1);
            }
            click(&mut cx, window, door);
            let queued = asked(&mut cx, view);
            let first = digits(&mut cx, view)
                .unwrap_or_else(|| panic!("{door} at {width}: the picker does not stay open"));
            let field = (width / 2., height / 2. - 60.);
            let to = (field.0 + 40., field.1 - 30.);
            press(&mut cx, window, field);
            drag(&mut cx, window, to);
            release(&mut cx, window, to);
            let chosen = digits(&mut cx, view).expect("a drag keeps it open");
            assert_ne!(chosen, first, "{door} at {width}: a drag picks a colour");
            click(&mut cx, window, "accent-apply");
            let argb = 0xFF00_0000 | u32::from_str_radix(&chosen[1..], 16).unwrap();
            assert_eq!(
                accent_in(&queued),
                json!({"accentSource": "custom", "customAccentColor": argb}),
                "{door} at {width}"
            );
            cx.update_window(window, |_, window, _| window.remove_window())
                .unwrap();
            cx.run_until_parked();
        }
    }
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn a_click_brings_denials_purple_back() {
    let mut cx = app();
    let view = opened(&mut cx, Device::Pc, (1000., 698.));
    let window: AnyWindowHandle = view.into();
    settle(&mut cx, view);
    let queued = asked(&mut cx, view);
    click(&mut cx, window, "accent-3");
    assert_eq!(
        accent_in(&queued)["customAccentColor"],
        json!(catalog::ACCENTS[2].1)
    );
    click(&mut cx, window, "accent-1");
    assert_eq!(
        accent_in(&queued),
        json!({"accentSource": "custom", "customAccentColor": 0xFF6B_3F73_u32})
    );
    let item = catalog::find("style.accent").unwrap();
    let picked = view.update(&mut cx, |view, _, _| view.picked(item));
    assert_eq!(picked.unwrap(), Some(1));
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn titles_rows_and_search_name_the_machine() {
    let mut cx = app();
    for (device, title, finds, misses) in [
        (Device::Pc, "About PC", "about pc", "about phone"),
        (Device::Phone, "About phone", "about phone", "about pc"),
    ] {
        let view = opened(&mut cx, device, (1000., 698.));
        let page = catalog::listed().find(|page| page.id == "about").unwrap();
        assert_eq!(crate::wording::here(page.title), title);
        assert!(home::says(page.title, finds));
        assert!(!home::says(page.title, misses));
        view.update(&mut cx, |view, _, _| {
            for (_, _, item) in catalog::items().filter(|(_, _, item)| view.applies(item)) {
                let phone = [Some(item.title), item.detail]
                    .into_iter()
                    .flatten()
                    .any(|text| crate::wording::names_a_phone(crate::wording::here(text)));
                assert!(!phone || device == Device::Phone, "{}", item.key);
            }
            for key in ["style.shade", "language.resize", "sound.vibration"] {
                let item = catalog::find(key).unwrap();
                assert_eq!(view.applies(item), device == Device::Phone, "{key}");
            }
        })
        .unwrap();
    }
}

#[test]
#[ignore = "opens a window; tools/build-app runs it in a private session"]
fn the_logo_keeps_its_shape_and_fits_every_window() {
    let mut cx = app();
    for (device, width) in [
        (Device::Pc, 1000.),
        (Device::Pc, 320.),
        (Device::Phone, 360.),
        (Device::Phone, 280.),
    ] {
        let view = opened(&mut cx, device, (width, 698.));
        let page = catalog::listed()
            .find(|page| page.id == "about-denial")
            .unwrap();
        view.update(&mut cx, |view, window, cx| {
            view.open(Screen::Page(page), window, cx)
        })
        .unwrap();
        settle(&mut cx, view);
        let logo = cx
            .update_window(view.into(), |_, window, _| {
                window.debug_bounds("licorice-lockup")
            })
            .unwrap()
            .expect("the logo is not drawn");
        let (wide, high) = (f32::from(logo.size.width), f32::from(logo.size.height));
        assert!((wide / high - 1650. / 226.).abs() < 0.1, "{wide} by {high}");
        assert!(high >= 24., "{high} high in a window {width} wide");
        assert!(f32::from(logo.origin.x) >= 0. && f32::from(logo.right()) <= width);
    }
}
