//! Desktop navigation and Quick settings. The catalog and its renderers
//! remain shared with the phone view.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use denial_look::mobile::TOUCH;
use denial_look::{Appearance, HOVER_FILL};
use denial_look_gpui::{Icon, color, control_fill, icon, solid};
use gpui::{
    Context, Div, FontWeight, Image, ImageFormat, MouseButton, ObjectFit, SharedString, div, img,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use serde::{Deserialize, Serialize};

use super::parts::tap;
use super::phone_home::Device;
use super::{Layer, Screen, Settings, wallpapers::Target};
use crate::wording::say;
use crate::{catalog, denial, wallpaper};

/// The title bar's mark is smaller in a window this wide or narrower.
const NARROW_BAR: f32 = 440.;

/// The Licorice Plugins mark for the resolved appearance, its colours as the
/// file has them: `svg()` would paint it in one.
fn brand_mark(appearance: Appearance) -> Arc<Image> {
    static DARK: LazyLock<Arc<Image>> =
        LazyLock::new(|| mark(include_bytes!("../../assets/licorice-mark-small-dark.svg")));
    static LIGHT: LazyLock<Arc<Image>> =
        LazyLock::new(|| mark(include_bytes!("../../assets/licorice-mark-small.svg")));
    fn mark(bytes: &[u8]) -> Arc<Image> {
        Arc::new(Image::from_bytes(ImageFormat::SVG, bytes.to_vec()))
    }
    match appearance {
        Appearance::Dark => DARK.clone(),
        Appearance::Light => LIGHT.clone(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Category {
    #[default]
    Quick,
    General,
    Bar,
    Background,
    Interface,
    Services,
    Plugins,
    Advanced,
    About,
}

impl Category {
    pub(super) const ALL: [Self; 9] = [
        Self::Quick,
        Self::General,
        Self::Bar,
        Self::Background,
        Self::Interface,
        Self::Services,
        Self::Plugins,
        Self::Advanced,
        Self::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::General => "General",
            Self::Bar => "Bar",
            Self::Background => "Background",
            Self::Interface => "Interface",
            Self::Services => "Services",
            Self::Plugins => "Plugins",
            Self::Advanced => "Advanced",
            Self::About => "About",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Quick => Icon::Settings,
            Self::General => Icon::Power,
            Self::Bar => Icon::Computer,
            Self::Background => Icon::Image,
            Self::Interface => Icon::Palette,
            Self::Services => Icon::Wifi,
            Self::Plugins => Icon::Gridlines,
            Self::Advanced => Icon::Code,
            Self::About => Icon::Info,
        }
    }

    /// The page a section is, for one that has no list of pages.
    fn page(self) -> Option<&'static catalog::Page> {
        match self {
            Self::Plugins => catalog::page("plugins"),
            _ => None,
        }
    }

    /// The sections on the rail: Plugins as its page is, only where there is
    /// a plugin manager or a running plugin has options.
    pub(super) fn offered() -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(|&category| category != Self::Plugins || category.page().is_some())
    }

    /// Whether the section's pages are listed beside the page.
    pub(super) fn lists(self) -> bool {
        !matches!(self, Self::Quick | Self::Plugins)
    }

    pub(super) fn of(id: &str) -> Self {
        match id {
            "layout" | "overlays" => Self::Bar,
            "style" | "monitor" => Self::Background,
            "display" | "displays" | "input" | "color" | "shortcuts" | "language" | "you"
            | "accessibility" => Self::Interface,
            "wifi" | "mobile" | "bluetooth" | "hotspot" | "location" | "remote-control"
            | "notifications" => Self::Services,
            "plugins" => Self::Plugins,
            "environment" | "developer" | "permissions" | "privacy" | "security" | "android" => {
                Self::Advanced
            }
            "about" | "about-denial" | "updates" => Self::About,
            _ => Self::General,
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Desktop {
    #[serde(skip)]
    pub(super) category: Category,
    collapsed: bool,
    #[serde(skip)]
    pub(super) compact: bool,
    pinned: Vec<String>,
    recent: Vec<String>,
}

impl Desktop {
    /// The folder for the state of apps.
    fn state() -> Option<PathBuf> {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
            })
    }

    pub(super) fn load() -> Self {
        Self::state()
            .map(|state| Self::load_from(&state))
            .unwrap_or_default()
    }

    /// What this app saved, or what it saved under the name it had before.
    fn load_from(state: &Path) -> Self {
        ["licorice-desktop-settings", "denial-desktop-settings"]
            .iter()
            .find_map(|name| std::fs::read(state.join(name).join("presentation.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save(&self) -> std::io::Result<()> {
        Self::state().map_or(Ok(()), |state| self.save_to(&state))
    }

    fn save_to(&self, state: &Path) -> std::io::Result<()> {
        let folder = state.join("licorice-desktop-settings");
        std::fs::create_dir_all(&folder)?;
        let path = folder.join("presentation.json");
        let pending = path.with_extension("tmp");
        std::fs::write(&pending, serde_json::to_vec(self)?)?;
        std::fs::rename(pending, path)
    }

    fn toggle_pin(&mut self, page: &str) {
        if self.pinned.iter().any(|saved| saved == page) {
            self.pinned.retain(|saved| saved != page);
        } else {
            self.pinned.push(page.to_owned());
        }
    }

    pub(super) fn record(&mut self, what: &str) -> bool {
        // Only these document commits are eligible. Permission and security
        // actions, service callbacks, and values never reach this history.
        if !matches!(
            what,
            "Theme" | "Accent colour" | "Surfaces" | "System bar edge" | "Window layout"
        ) {
            return false;
        }
        self.recent.retain(|item| item != what);
        self.recent.insert(0, what.to_owned());
        self.recent.truncate(6);
        true
    }

    pub(super) fn rail_width(&self) -> f32 {
        if self.collapsed || self.compact {
            64.
        } else {
            148.
        }
    }
}

/// Between two cards of the Quick page.
const CARD_GAP: f32 = 8.;
/// The narrowest Quick page that has its cards side by side.
const PAIRED: f32 = 640.;

/// What a choice's thumbnail draws: the wallpaper alone, a colour, or a
/// choice by its index.
enum Shows {
    Wallpaper,
    Colour(u32),
    Edge(usize),
    Material(usize),
}

/// Two cards in `width`: side by side, `share` of it to the first, or one
/// under the other where they do not fit.
fn card_pair(width: f32, share: f32, first: Div, second: Div) -> Div {
    let row = div().flex().gap(px(CARD_GAP));
    if width < PAIRED {
        return row.flex_col().child(first).child(second);
    }
    let one = ((width - CARD_GAP) * share).round();
    row.child(first.flex_none().w(px(one)))
        .child(second.flex_1())
}

impl Settings {
    pub(super) fn save_desktop(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.desktop.save() {
            log::warn!("Could not save presentation preferences: {error}");
            self.note("Could not save presentation preferences", cx);
        }
        cx.notify();
    }

    pub(super) fn step_section(
        &mut self,
        direction: isize,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.picking_accent() {
            return;
        }
        let sections: Vec<_> = Category::offered().collect();
        let index = sections
            .iter()
            .position(|&category| category == self.desktop.category)
            .unwrap_or(0);
        let next = (index as isize + direction).rem_euclid(sections.len() as isize) as usize;
        self.select_section(sections[next], window, cx);
        // In a low window the rail scrolls.
        self.scrolls
            .entry(super::RAIL)
            .or_default()
            .scroll_to_item(next);
    }

    pub(super) fn select_section(
        &mut self,
        category: Category,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.search
            .update(cx, |search, cx| search.set_text(String::new(), cx));
        self.desktop.category = category;
        self.scrolls.remove(super::SIDEBAR);
        let screen = category.page().map_or(Screen::Home, Screen::Page);
        self.open(screen, window, cx);
        cx.notify();
    }

    /// The title bar, on every screen at every width: Denial draws none for
    /// this window, so on a PC it is what moves and closes it.
    pub(super) fn chrome(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let phone = self.device == Device::Phone;
        let pinned = self
            .selected_page()
            .filter(|_| matches!(self.screen, Screen::Page(_)));
        let badge = div().flex_none().flex().items_center().whitespace_nowrap();
        let name = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.));
        let label = div()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::BOLD)
            .child("Desktop Settings for Denial");
        let name = if phone {
            name.pl(px(6.))
                .child(icon(Icon::Settings, px(18.), solid(look.accent_text)).flex_none())
                .child(label.flex_1())
                .child(
                    badge
                        .gap(px(6.))
                        .text_size(px(13.))
                        .text_color(solid(look.palette.secondary))
                        .child(icon(Icon::Device, px(18.), solid(look.accent_text)))
                        .child("Phone view"),
                )
        } else {
            let narrow = self.window_pixels.0 as f32 / self.scale <= NARROW_BAR;
            let (mark, gap) = if narrow { (19., 5.) } else { (27., 8.) };
            name.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                .gap(px(gap))
                .child(img(brand_mark(look.appearance)).size(px(mark)).flex_none())
                .child(label)
                .child(
                    badge
                        .rounded_full()
                        .px(px(8.))
                        .py(px(4.))
                        .bg(control_fill(look))
                        .gap(px(5.))
                        .child(icon(Icon::Computer, px(13.), solid(look.accent_text)))
                        .child("PC · Desktop"),
                )
        };
        div()
            .flex()
            .items_center()
            // A phone's icon buttons carry their own room.
            .when(!phone, |bar| bar.gap(px(8.)))
            .px(px(10.))
            .h(px(48.))
            .flex_none()
            .child(name)
            // In one pane the home screen has its own search.
            .children(
                self.wide
                    .then(|| div().w(px(280.)).child(self.home_top(Layer::Shown, cx))),
            )
            .children(pinned.map(|id| {
                let active = self.desktop.pinned.iter().any(|page| page == id);
                let said = if active { "Unpin page" } else { "Pin page" };
                let button = if self.wide {
                    self.desktop_button("pin-page", said, active)
                } else {
                    self.pin_icon(said, active)
                };
                button.on_click(cx.listener(move |view, _, _, cx| {
                    view.desktop.toggle_pin(id);
                    view.save_desktop(cx);
                }))
            }))
            .child(
                self.icon_button("close-settings", Icon::Close, true, cx, |_, window, _| {
                    window.remove_window()
                })
                .aria_label("Close"),
            )
    }

    /// The pin button where its words do not fit.
    fn pin_icon(&self, said: &'static str, active: bool) -> gpui::Stateful<Div> {
        let look = &self.look;
        div()
            .id("pin-page")
            .focusable()
            .tab_stop(true)
            .aria_label(said)
            .flex_none()
            .size(px(TOUCH))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .cursor_pointer()
            .when(active, |button| button.bg(solid(look.accent)))
            .child(icon(
                Icon::Pin,
                px(20.),
                solid(if active {
                    look.on_accent
                } else {
                    look.palette.foreground
                }),
            ))
    }

    pub(super) fn desktop_rail(&self, scroll: &gpui::ScrollHandle, cx: &mut Context<Self>) -> Div {
        let collapsed = self.desktop.collapsed || self.desktop.compact;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.desktop.rail_width()))
            .children((!self.desktop.compact).then(|| {
                let said = if collapsed { "Expand" } else { "Collapse" };
                let toggle = self
                    .rail_button("collapse-rail", said, false)
                    .flex_none()
                    .size(px(44.))
                    .mb(px(5.))
                    .when(collapsed, |toggle| toggle.self_center())
                    .child(icon(
                        Icon::List,
                        px(20.),
                        solid(self.look.palette.secondary),
                    ))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.desktop.collapsed = !view.desktop.collapsed;
                        view.save_desktop(cx);
                    }));
                self.hinted(toggle, said)
            }))
            .child(
                div()
                    .id(super::RAIL)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .flex()
                    .flex_col()
                    .children(Category::offered().map(|category| {
                        let active = self.desktop.category == category;
                        self.section_button(category.label(), category.icon(), active)
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.select_section(category, window, cx);
                            }))
                    })),
            )
    }

    fn desktop_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> gpui::Stateful<Div> {
        let label = label.into();
        self.blank_button(id, label.clone(), active).child(label)
    }

    /// A row of the rail: the icon before its label, or above it when the
    /// rail is collapsed.
    fn section_button(
        &self,
        label: &'static str,
        symbol: Icon,
        active: bool,
    ) -> gpui::Stateful<Div> {
        let ink = if active {
            self.look.on_accent
        } else {
            self.look.palette.secondary
        };
        let id = (gpui::ElementId::Name("section".into()), label);
        // As high as a finger wants, less when the window is low.
        let button = self
            .rail_button(id, label, active)
            .h(px(48.))
            .min_h(px(38.));
        if self.desktop.collapsed || self.desktop.compact {
            button.flex_col().gap(px(3.)).text_size(px(10.))
        } else {
            button
                .justify_start()
                .px(px(13.))
                .gap(px(10.))
                .text_size(px(14.))
        }
        .child(icon(symbol, px(19.), solid(ink)).flex_none())
        .child(label)
    }

    /// A round-ended button of the rail. Only the active one is filled; the
    /// rest lie on the window until the pointer is over them.
    fn rail_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        active: bool,
    ) -> gpui::Stateful<Div> {
        let look = &self.look;
        let hover = color(look.palette.foreground, HOVER_FILL);
        div()
            .id(id)
            .focusable()
            .tab_stop(true)
            .aria_label(label)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(24.))
            .cursor_pointer()
            .font_weight(FontWeight::SEMIBOLD)
            .map(|button| {
                if active {
                    button
                        .bg(solid(look.accent))
                        .text_color(solid(look.on_accent))
                } else {
                    button
                        .text_color(solid(look.palette.secondary))
                        .hover(move |button| button.bg(hover))
                }
            })
    }

    /// A button that says `label` to assistive tools and shows what it is
    /// given.
    fn blank_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> gpui::Stateful<Div> {
        let look = &self.look;
        let label = label.into();
        div()
            .id(id)
            .focusable()
            .tab_stop(true)
            .aria_label(label)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .min_h(px(match self.device {
                Device::Pc => 38.,
                Device::Phone => TOUCH,
            }))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(9.))
            .cursor_pointer()
            .bg(if active {
                solid(look.accent)
            } else {
                control_fill(look)
            })
            .text_color(solid(if active {
                look.on_accent
            } else {
                look.palette.foreground
            }))
    }

    pub(super) fn desktop_pages(&self, selected: Option<&str>, cx: &mut Context<Self>) -> Vec<Div> {
        let query = self.search.read(cx).text().trim().to_lowercase();
        if !query.is_empty() {
            return self.found(&query, selected, Layer::Shown, cx);
        }
        catalog::listed()
            .filter(|page| Category::of(page.id) == self.desktop.category)
            .map(|page| {
                let scope = match page.id {
                    "layout" | "overlays" | "displays" | "monitor" | "shortcuts" => "PC settings",
                    _ => "Shared settings",
                };
                div().child(self.page_row(
                    page,
                    Some(scope.into()),
                    (true, true),
                    selected == Some(page.id),
                    Layer::Shown,
                    cx,
                ))
            })
            .collect()
    }

    fn desktop_wallpaper(&self) -> Option<(&str, PathBuf)> {
        let target = if self.monitor.is_some() {
            Target::Monitor
        } else {
            Target::Desktop
        };
        let picture = self.wallpaper_of(target)?;
        let (path, _) = self.wallpapers.previews.get(&picture.resource)?;
        Some((&picture.resource, path.clone()))
    }

    /// The wallpaper with what a choice does to it drawn over it.
    fn thumbnail(&self, shows: Shows) -> Div {
        let look = &self.look;
        let art = div()
            .relative()
            .flex_none()
            .w(px(64.))
            // As most wallpapers are: rounding holds on a picture that fits.
            .h(px(36.))
            .rounded(px(5.))
            .overflow_hidden()
            .bg(solid(look.palette.glass))
            .children(self.desktop_wallpaper().map(|(_, path)| {
                img(path)
                    .size_full()
                    .rounded(px(5.))
                    .object_fit(ObjectFit::Cover)
            }));
        let layer = || {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(5.))
        };
        let art = match shows {
            Shows::Wallpaper => art,
            Shows::Colour(rgb) => art.child(layer().bg(linear_gradient(
                115.,
                linear_color_stop(color(rgb, 0.45), 0.),
                linear_color_stop(solid(rgb), 1.),
            ))),
            Shows::Edge(edge) => {
                // Off the edge, so that it never runs into a selected
                // button of its own colour.
                let bar = div().absolute().rounded(px(2.)).bg(solid(look.accent));
                art.child(layer().bg(color(look.palette.canvas, 0.35)))
                    .child(match edge {
                        0 => bar.top(px(4.)).left(px(5.)).right(px(5.)).h(px(4.)),
                        1 => bar.bottom(px(4.)).left(px(5.)).right(px(5.)).h(px(4.)),
                        2 => bar.left(px(5.)).top(px(4.)).bottom(px(4.)).w(px(4.)),
                        _ => bar.right(px(5.)).top(px(4.)).bottom(px(4.)).w(px(4.)),
                    })
            }
            Shows::Material(material) => {
                let pane = div()
                    .absolute()
                    .top(px(6.))
                    .bottom(px(6.))
                    .left(px(10.))
                    .right(px(10.))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(color(look.palette.foreground, 0.55));
                let tint = |from: f32, to: f32| {
                    linear_gradient(
                        150.,
                        linear_color_stop(color(look.accent, from), 0.),
                        linear_color_stop(color(look.accent, to), 1.),
                    )
                };
                // Rounded to fit inside the pane's rim.
                let fill = || div().size_full().rounded(px(3.));
                art.child(match material {
                    // The wallpaper stays sharp through Glass, runs together
                    // behind Blur and does not show through Solid.
                    0 => pane.bg(tint(0.35, 0.08)),
                    1 => pane
                        .bg(color(look.palette.canvas, 0.8))
                        .child(fill().bg(tint(0.85, 0.35))),
                    _ => pane
                        .bg(solid(look.palette.canvas))
                        .child(fill().bg(color(look.accent, 0.4))),
                })
            }
        };
        art.child(
            layer()
                .border_1()
                .border_color(color(look.palette.foreground, 0.3)),
        )
    }

    /// A choice in a card: a small picture of it above its name.
    fn choice_tile(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        shows: Shows,
        active: bool,
    ) -> gpui::Stateful<Div> {
        self.blank_button(id, label, active)
            .flex_1()
            .flex_col()
            // Four of them fit a window as narrow as 360.
            .px(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.thumbnail(shows))
            .child(label)
    }

    /// The options of the setting `key`, a tile for each.
    fn tiles(
        &self,
        key: &'static str,
        labels: &'static [&'static str],
        shows: fn(usize) -> Shows,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(item) = catalog::find(key) else {
            return div();
        };
        let selected = self.picked(item);
        div()
            .flex_1()
            .flex()
            .gap(px(5.))
            .children(labels.iter().enumerate().map(|(index, &label)| {
                self.choice_tile((key, index), label, shows(index), selected == Some(index))
                    .on_click(tap(cx, move |view, window, cx| {
                        view.pick_option(item, index, window, cx)
                    }))
            }))
    }

    /// Where the accent comes from: a colour of one's own or the wallpaper,
    /// and under them the ready colours.
    fn accents(&self, cx: &mut Context<Self>) -> Div {
        let Some(item) = catalog::find("style.accent") else {
            return div();
        };
        let look = &self.look;
        let selected = self.picked(item);
        let own = self
            .kept("appearance.customAccentColor")
            .and_then(|value| value.as_u64())
            .map_or(look.accent, |argb| argb as u32 & 0xff_ffff);
        let custom = catalog::find("style.customAccent").map(|custom| {
            self.choice_tile(
                "custom-accent",
                "Custom",
                Shows::Colour(own),
                selected.is_none(),
            )
            .debug_selector(|| "accent-custom".into())
            .on_click(tap(cx, move |view, window, cx| {
                view.act(custom, window, cx)
            }))
        });
        let wallpaper = self
            .choice_tile(
                (item.key, 0usize),
                "Wallpaper",
                Shows::Wallpaper,
                selected == Some(0),
            )
            .on_click(tap(cx, move |view, window, cx| {
                view.pick_option(item, 0, window, cx)
            }));
        let ready = catalog::ACCENTS
            .iter()
            .enumerate()
            .map(|(index, &(name, argb))| {
                let option = index + 1;
                let ring = if selected == Some(option) {
                    solid(look.palette.foreground)
                } else {
                    color(look.palette.foreground, 0.)
                };
                let swatch = div()
                    .id((item.key, option))
                    .debug_selector(|| format!("accent-{option}"))
                    .focusable()
                    .tab_stop(true)
                    .aria_label(name)
                    .size(px(28.))
                    .p(px(3.))
                    .rounded_full()
                    .border_2()
                    .border_color(ring)
                    .cursor_pointer()
                    .child(div().size_full().rounded_full().bg(solid(argb & 0xff_ffff)))
                    .on_click(tap(cx, move |view, window, cx| {
                        view.pick_option(item, option, window, cx)
                    }));
                self.hinted(swatch, name)
            })
            .collect::<Vec<_>>();
        let any = self.any_accent(selected.is_none(), cx);
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(5.))
                    .children(custom)
                    .child(wallpaper),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .max_w(px(300.))
                    .px(px(4.))
                    .children(ready)
                    .child(any),
            )
            // Under the first swatch, the colour Denial comes with.
            .child(
                div()
                    .mt(px(-5.))
                    .px(px(4.))
                    .text_size(px(11.))
                    .text_color(solid(look.palette.secondary))
                    .child(say("Default")),
            )
    }

    /// A card of the Quick page.
    fn card(&self) -> Div {
        let palette = &self.look.palette;
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(15.))
            .bg(color(palette.foreground, 0.05))
            .border_1()
            .border_color(color(palette.foreground, 0.12))
    }

    fn card_title(&self, title: &'static str) -> Div {
        div()
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .child(title)
    }

    fn section_title(&self, symbol: Icon, title: &'static str) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(9.))
            .pt(px(10.))
            .pb(px(2.))
            .child(icon(symbol, px(20.), solid(self.look.accent_text)).flex_none())
            .child(self.title(title))
    }

    /// A row of a card that opens the page `id`; faint and still where this
    /// machine does not have it.
    fn start_row(
        &self,
        id: &'static str,
        identity: &'static str,
        title: &'static str,
        detail: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let palette = &self.look.palette;
        let page = catalog::page(id);
        let row = div()
            .id(identity)
            .aria_label(title)
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(50.))
            .px(px(6.))
            .rounded(px(9.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .child(title)
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(solid(palette.secondary))
                            .child(if page.is_some() {
                                detail
                            } else {
                                "Not available here"
                            }),
                    ),
            );
        let Some(page) = page else {
            return row.opacity(0.55);
        };
        let hover = color(palette.foreground, HOVER_FILL);
        row.focusable()
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |row| row.bg(hover))
            .child(icon(Icon::Chevron, px(18.), solid(palette.foreground)).flex_none())
            .on_click(tap(cx, move |view, window, cx| {
                view.open(Screen::Page(page), window, cx)
            }))
    }

    fn destination(
        &self,
        id: &str,
        identity: impl Into<gpui::ElementId>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        if let Some(page) = catalog::page(id) {
            self.desktop_button(identity, say(page.title), false)
                .on_click(tap(cx, move |view, window, cx| {
                    view.open(Screen::Page(page), window, cx)
                }))
        } else {
            let label = catalog::GROUPS
                .iter()
                .flat_map(|group| group.pages)
                .find(|page| page.id == id)
                .map_or("Setting", |page| page.title);
            self.desktop_button(identity, format!("{label} unavailable"), false)
                .opacity(0.55)
        }
    }

    /// What was changed last, each leading to its page.
    pub(super) fn history(&self, cx: &mut Context<Self>) -> Div {
        let recent: Vec<_> = self
            .desktop
            .recent
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let route = if matches!(label.as_str(), "System bar edge" | "Window layout") {
                    "layout"
                } else {
                    "style"
                };
                let button = self.desktop_button(("recent", index), label.clone(), false);
                match catalog::page(route) {
                    Some(page) => button.on_click(tap(cx, move |view, window, cx| {
                        view.open(Screen::Page(page), window, cx)
                    })),
                    None => button,
                }
            })
            .collect();
        let empty = recent.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(self.list_label("Recently changed"))
            .children(recent)
            .children(empty.then(|| self.notice_row("No recent changes")))
            .children((!empty).then(|| {
                self.desktop_button("clear-recent", "Clear history", false)
                    .on_click(tap(cx, |view, _, cx| {
                        view.desktop.recent.clear();
                        view.save_desktop(cx);
                    }))
            }))
    }

    fn list_label(&self, label: &'static str) -> Div {
        match self.device {
            Device::Phone => self.phone_label(label).pt(px(8.)),
            Device::Pc => self.card_title(label),
        }
    }

    pub(super) fn pins(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(self.list_label("Pinned settings"))
            .children(
                self.desktop
                    .pinned
                    .iter()
                    .enumerate()
                    .map(|(index, id)| self.destination(id, ("pin", index), cx))
                    .collect::<Vec<_>>(),
            )
            .children(
                self.desktop
                    .pinned
                    .is_empty()
                    .then(|| self.notice_row("Pin a page from its title bar")),
            )
    }

    /// What the pane shows before a page is picked; `width` is the room it
    /// has.
    pub(super) fn desktop_start(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let section = self.desktop.category;
        if section == Category::Quick {
            let pins = self.card().child(self.pins(cx));
            let history = self.card().child(self.history(cx));
            return self
                .quick(width - 20., cx)
                .p(px(10.))
                .child(self.section_title(Icon::Pin, "Your shortcuts"))
                .child(card_pair(width - 20., 0.5, pins, history));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(10.))
            .child(self.title(section.label()))
            .child(self.notice_row("Select a setting"))
            .when(section == Category::Advanced, |start| {
                start.child(self.pins(cx)).child(self.history(cx))
            })
    }

    /// The Quick page: the desktop as it looks, and cards of what is changed
    /// most. The cards stand side by side where `width` has the room.
    pub(super) fn quick(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let accents = self
            .card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .size(px(13.))
                            .rounded_full()
                            .bg(solid(self.look.accent)),
                    )
                    .child(self.card_title("Accent source")),
            )
            .child(self.accents(cx));
        let surfaces = self
            .card()
            .child(self.card_title("Surfaces"))
            .child(self.tiles(
                "style.material",
                &["Glass", "Blur", "Solid"],
                Shows::Material,
                cx,
            ));
        let bar = self
            .card()
            .child(self.card_title("Bar position"))
            .child(self.tiles(
                "layout.barEdge",
                &["Top", "Bottom", "Left", "Right"],
                Shows::Edge,
                cx,
            ))
            .child(self.separator(0.))
            .child(self.start_row(
                "layout",
                "quick-bar",
                "System bar",
                "Placement and thickness",
                cx,
            ));
        let windows = self
            .card()
            .child(self.card_title("Display and windows"))
            .child(self.start_row(
                "displays",
                "quick-displays",
                "Displays",
                "Arrangement and refresh rate",
                cx,
            ))
            .child(self.separator(0.))
            .child(self.start_row(
                "layout",
                "quick-layout",
                "Window layout",
                "Stacking, tiling and workspaces",
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(self.hero(width >= PAIRED, cx))
            // Six ready colours need more than the mockup's 1 to 1.55.
            .child(card_pair(width, 0.41, accents, surfaces))
            .child(self.section_title(Icon::Computer, "Bar & screen"))
            .child(card_pair(width, 0.5, bar, windows))
    }

    /// The wallpaper with the way to change it, and the theme.
    fn hero(&self, paired: bool, cx: &mut Context<Self>) -> Div {
        const RADIUS: f32 = 22.;
        let look = &self.look;
        // GPUI clips what is inside to a rectangle, so every layer rounds
        // its own corners.
        let layer = || {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(RADIUS))
        };
        let wallpaper = self.desktop_wallpaper();
        let name = wallpaper
            .as_ref()
            .map_or_else(|| "Wallpaper".into(), |(name, _)| wallpaper::name(name));
        let shade = linear_gradient(
            90.,
            linear_color_stop(color(look.palette.canvas, 0.82), 0.),
            linear_color_stop(color(look.palette.canvas, 0.12), 1.),
        );
        let change = self
            .blank_button("wallpaper-picker", "Change wallpaper", false)
            .rounded_full()
            .px(px(14.))
            .gap(px(8.))
            .bg(color(look.palette.canvas, 0.6))
            .border_1()
            .border_color(color(look.palette.foreground, 0.25))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon(Icon::Image, px(16.), solid(look.palette.foreground)))
            .child("Change wallpaper")
            .on_click(tap(cx, |view, window, cx| {
                view.open(
                    if view.monitor.is_some() {
                        Screen::MonitorWallpapers
                    } else {
                        Screen::Wallpapers
                    },
                    window,
                    cx,
                )
            }));
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(if paired { 46. } else { 34. }))
                    .line_height(gpui::relative(1.1))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child("Your desktop"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(14.))
                    .child(icon(Icon::Image, px(16.), solid(look.palette.foreground)))
                    .child(name),
            )
            .child(change);
        let body = div().relative().flex().gap(px(16.)).p(px(22.));
        let body = if paired {
            body.min_h(px(222.))
                .items_end()
                .child(words.flex_1())
                .child(self.themes(cx).flex_none().w(px(180.)))
        } else {
            body.flex_col().child(words).child(self.themes(cx))
        };
        div()
            .relative()
            .rounded(px(RADIUS))
            .bg(solid(look.palette.glass))
            .children(wallpaper.map(|(_, path)| {
                img(path)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(RADIUS))
                    .object_fit(ObjectFit::Cover)
            }))
            .child(layer().bg(shade))
            .child(
                layer()
                    .border_1()
                    .border_color(color(look.palette.foreground, 0.2)),
            )
            .child(body)
    }

    fn themes(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let theme = self
            .kept("appearance.colorSchemePreference")
            .and_then(|value| value.as_str())
            .unwrap_or("preferDark");
        let mut button = |label: &'static str,
                      value: &'static str,
                      appearance: denial::Appearance,
                      symbol: Option<Icon>| {
            let active = theme == value;
            let ink = if active {
                look.on_accent
            } else {
                look.palette.foreground
            };
            self.blank_button(
                (gpui::ElementId::Name("theme".into()), value),
                label,
                active,
            )
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .when_some(symbol, |button, symbol| {
                button
                    .flex_1()
                    .flex_col()
                    .h(px(62.))
                    .child(icon(symbol, px(22.), solid(ink)))
            })
            .child(label)
            .on_click(tap(cx, move |view, _, cx| {
                view.change(
                    "Theme",
                    move |document| denial::set_appearance(document, appearance),
                    cx,
                )
            }))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .p(px(8.))
            .rounded(px(17.))
            .bg(color(look.palette.canvas, 0.75))
            .border_1()
            .border_color(color(look.palette.foreground, 0.2))
            .child(self.card_title("Theme").px(px(4.)).pb(px(2.)))
            .child(
                div()
                    .flex()
                    .gap(px(5.))
                    .child(button(
                        "Dark",
                        "preferDark",
                        denial::Appearance::Dark,
                        Some(Icon::Moon),
                    ))
                    .child(button(
                        "Light",
                        "preferLight",
                        denial::Appearance::Light,
                        Some(Icon::Sun),
                    )),
            )
            .child(button(
                "System preference",
                "noPreference",
                denial::Appearance::NoPreference,
                None,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Category, Desktop};

    #[test]
    fn all_catalog_pages_have_a_section() {
        for page in crate::catalog::GROUPS.iter().flat_map(|group| group.pages) {
            assert!(Category::ALL.contains(&Category::of(page.id)));
            assert_ne!(Category::of(page.id), Category::Quick);
        }
    }

    #[test]
    fn history_only_keeps_confirmed_appearance_and_layout_labels() {
        let mut desktop = Desktop::default();
        assert!(!desktop.record("Change PIN"));
        assert!(!desktop.record("App permissions"));
        assert!(desktop.record("Theme"));
        assert!(desktop.record("Surfaces"));
        assert!(desktop.record("Theme"));
        assert_eq!(desktop.recent, ["Theme", "Surfaces"]);
        desktop.toggle_pin("display");
        desktop.toggle_pin("display");
        assert!(desktop.pinned.is_empty());
    }

    #[test]
    fn pins_kept_under_the_earlier_name_come_along_once() {
        let state = std::env::temp_dir().join(format!("licorice-pins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        let old = state.join("denial-desktop-settings");
        std::fs::create_dir_all(&old).unwrap();
        assert!(Desktop::load_from(&state).pinned.is_empty());
        std::fs::write(
            old.join("presentation.json"),
            r#"{"collapsed":true,"pinned":["display"],"recent":["Theme"]}"#,
        )
        .unwrap();

        let mut desktop = Desktop::load_from(&state);
        assert!(desktop.collapsed);
        assert_eq!(desktop.pinned, ["display"]);
        assert_eq!(desktop.recent, ["Theme"]);

        // From the first save on, the new file alone counts.
        desktop.toggle_pin("display");
        desktop.save_to(&state).unwrap();
        assert!(Desktop::load_from(&state).pinned.is_empty());
        std::fs::remove_dir_all(&state).unwrap();
    }
}
