//! The phone view: Quick settings with what a phone is asked for most, and
//! the groups that lead to every other page. One pane, one thing at a time;
//! the pages themselves are the ones a PC shows.

use denial_look::mobile::TOUCH;
use denial_look_gpui::{Icon, color, control_fill, icon, island, say, solid};
use gpui::{
    Context, Div, FontWeight, ObjectFit, SharedString, Stateful, div, img, linear_color_stop,
    linear_gradient, prelude::*, px,
};

use super::parts::{Fill, ROW_PAD};
use super::{Dialog, Layer, Screen, Settings, wallpapers::Target};
use crate::catalog::{self, Kind, Page};

/// The content's width at most: past it a row's name and its control are
/// too far apart to read as one.
pub(super) const WIDEST: f32 = 720.0;
/// A row's least height: two lines of text, and a finger.
const ROW: f32 = 60.0;
const HERO: f32 = 141.0;

/// What Settings runs on, as Denial's session says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Device {
    Pc,
    Phone,
}

impl Device {
    /// Denial's session always exports its shell profile, `mobile` or
    /// `desktop`, to what it starts. A window's width says nothing: a PC
    /// window can be narrow. Without the variable this is a PC, whose title
    /// bar is the only way to move the window.
    pub(super) fn from_profile(profile: Option<&str>) -> Self {
        match profile {
            Some("mobile") => Self::Phone,
            _ => Self::Pc,
        }
    }

    pub(super) fn here() -> Self {
        Self::from_profile(std::env::var("DENIAL_SHELL_PROFILE").ok().as_deref())
    }

    /// Whether the list stands beside the page in a window `width` wide.
    pub(super) fn two_panes(self, width: f32) -> bool {
        self == Self::Pc && width >= super::SIDEBAR_WIDTH + super::DETAIL_MIN_WIDTH
    }
}

/// Pages under one row of Browse settings.
#[derive(Debug, PartialEq)]
pub(super) struct PhoneGroup {
    /// What its scroll position is kept under.
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    detail: &'static str,
    scope: &'static str,
    pages: &'static [&'static str],
}

impl PhoneGroup {
    pub(super) fn holds(&self, page: &Page) -> bool {
        self.pages.contains(&page.id)
    }

    /// Its pages this machine has.
    fn listed(&self) -> impl Iterator<Item = &'static Page> {
        self.pages
            .iter()
            .filter_map(|id| catalog::listed().find(|page| page.id == *id))
    }
}

pub(super) const PHONE_GROUPS: &[PhoneGroup] = &[
    PhoneGroup {
        id: "group-appearance",
        title: "Appearance",
        detail: "Wallpaper, style and screen",
        scope: "Shared settings",
        pages: &["style", "display", "color"],
    },
    PhoneGroup {
        id: "group-connections",
        title: "Connections",
        detail: "Wi-Fi, Bluetooth and location",
        scope: "Shared settings",
        pages: &["wifi", "bluetooth", "location"],
    },
    PhoneGroup {
        id: "group-sound-power",
        title: "Sound & power",
        detail: "Sound, notifications and battery",
        scope: "Shared settings",
        pages: &["sound", "notifications", "power", "battery"],
    },
    PhoneGroup {
        id: "group-privacy-security",
        title: "Privacy & security",
        detail: "Lock screen, privacy and permissions",
        scope: "Shared settings",
        pages: &["security", "privacy", "permissions"],
    },
    PhoneGroup {
        id: "group-calls-touch",
        title: "Calls & touch",
        detail: "Mobile network, hotspot and lights",
        scope: "Phone settings",
        pages: &["mobile", "hotspot", "lights"],
    },
    PhoneGroup {
        id: "group-system",
        title: "System",
        detail: "Apps, storage, language and updates",
        scope: "Shared settings",
        pages: &[
            "you",
            "apps",
            "android",
            "storage",
            "language",
            "time",
            "accessibility",
            "updates",
            "plugins",
            "developer",
            "environment",
            "about",
            "about-denial",
        ],
    },
    PhoneGroup {
        id: "group-windows-input",
        title: "Windows & input",
        detail: "For a connected monitor, keyboard or mouse",
        scope: "PC settings",
        pages: &[
            "layout",
            "overlays",
            "displays",
            "monitor",
            "input",
            "shortcuts",
            "remote-control",
        ],
    },
];

impl Settings {
    /// Whether the search field shows without being asked for: beside a
    /// page, and in the phone view.
    pub(super) fn search_stays(&self) -> bool {
        self.wide || self.device == Device::Phone
    }

    /// The screen Back goes to from the shown one: a page opened from a
    /// phone's group goes back to that group.
    pub(super) fn before(&self) -> Screen {
        if let (Screen::Page(page), Some(group)) = (&self.screen, self.phone_group)
            && group.holds(page)
        {
            return Screen::Group(group);
        }
        Self::parent(&self.screen)
    }

    /// Quick settings, a phone's home screen.
    pub(super) fn phone_home(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        let mut parts = vec![
            div()
                .px(px(2.))
                .pt(px(8.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::BOLD)
                        .child(say("Quick settings")),
                )
                .child(self.phone_scope("Phone controls and shared preferences")),
            self.phone_hero(layer, cx),
        ];

        let mut common = Vec::new();
        if let Some(item) = catalog::find("style.material") {
            common.push(self.phone_surfaces(item, layer, cx));
        }
        if let Some(item) = catalog::find("notifications.dnd") {
            let row = self
                .phone_row(item.key, item.title, item.detail, common.is_empty(), true)
                .child(self.toggle(self.on(item)));
            common.push(self.live(row, layer.live(), cx, move |this, _, cx| {
                this.flip(item, cx)
            }));
        }
        parts.push(self.phone_section("Common controls", common));

        let pages: Vec<_> = ["mobile", "display", "sound"]
            .into_iter()
            .filter_map(catalog::page)
            .collect();
        let count = pages.len();
        let rows = pages.into_iter().enumerate().map(|(ix, page)| {
            let badge = (page.id == "mobile").then_some("Phone");
            self.phone_page(page, badge, (ix == 0, ix + 1 == count), layer, cx)
        });
        parts.push(self.phone_section("Phone settings", rows.collect()));

        let groups: Vec<_> = PHONE_GROUPS
            .iter()
            .filter(|group| group.listed().next().is_some())
            .collect();
        let count = groups.len();
        let rows = groups.into_iter().enumerate().map(|(ix, group)| {
            let row = self
                .phone_row(
                    group.id,
                    group.title,
                    Some(group.detail),
                    ix == 0,
                    ix + 1 == count,
                )
                .child(self.chevron().flex_none());
            self.live(row, layer.live(), cx, move |this, window, cx| {
                this.open(Screen::Group(group), window, cx)
            })
        });
        parts.push(self.phone_section("Browse settings", rows.collect()));
        parts.push(self.pins(cx));
        parts.push(self.history(cx));
        parts
    }

    /// The pages of `group`, under what they apply to.
    pub(super) fn phone_group_screen(
        &self,
        group: &'static PhoneGroup,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let pages: Vec<_> = group.listed().collect();
        let count = pages.len();
        let rows = pages
            .into_iter()
            .enumerate()
            .map(|(ix, page)| self.phone_page(page, None, (ix == 0, ix + 1 == count), layer, cx));
        let rows = self.phone_rows(rows.collect());
        vec![self.phone_scope(group.scope).px(px(2.)).pt(px(4.)), rows]
    }

    fn phone_scope(&self, text: &'static str) -> Div {
        div()
            .text_size(px(14.))
            .text_color(solid(self.look.palette.secondary))
            .child(say(text))
    }

    /// The home screen's wallpaper, and the way to what is done with it.
    fn phone_hero(&self, layer: Layer, cx: &mut Context<Self>) -> Div {
        let canvas = self.look.palette.canvas;
        let radius = px(self.look.group_radius());
        let picture = self
            .wallpaper_of(Target::Home)
            .and_then(|picture| self.wallpapers.previews.get(&picture.resource))
            .map(|(path, _)| path.clone());
        div()
            .relative()
            .h(px(HERO))
            .rounded(radius)
            .overflow_hidden()
            .bg(solid(self.look.palette.raised))
            .children(picture.map(|path| {
                img(path)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover)
            }))
            // The name stays readable over any picture.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(radius)
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(color(canvas, 0.05), 0.),
                        linear_color_stop(color(canvas, 0.82), 0.75),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left(px(18.))
                    .right(px(18.))
                    .bottom(px(14.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::BOLD)
                            .child(say("Wallpaper & style")),
                    )
                    .child(
                        self.button(
                            "open-appearance",
                            "Open appearance",
                            Fill::Accent,
                            layer.live(),
                            cx,
                            |this, window, cx| {
                                if this.dialog.is_open() {
                                    return this.dismiss(window, cx);
                                }
                                if let Some(page) = catalog::page("style") {
                                    this.open(Screen::Page(page), window, cx)
                                }
                            },
                        )
                        .flex_none()
                        .rounded_full(),
                    ),
            )
    }

    /// What windows and panels are made of, picked from a dialog: side by
    /// side the options leave no room for the row's name.
    fn phone_surfaces(
        &self,
        item: &'static catalog::Item,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Kind::Segmented(options, _) = item.kind else {
            return div().id(item.key);
        };
        let picked = self.picked(item);
        let shown = picked
            .and_then(|ix| options.get(ix))
            .copied()
            .unwrap_or_default();
        let row = self
            .phone_row(item.key, item.title, None, true, false)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(9.))
                    .bg(control_fill(&self.look))
                    .child(say(shown))
                    .child(icon(
                        Icon::ChevronDown,
                        px(16.),
                        solid(self.look.palette.secondary),
                    )),
            );
        self.live(row, layer.live(), cx, move |this, _, cx| {
            this.show(
                Dialog::Pick {
                    title: item.title.into(),
                    options: options.iter().map(|&option| option.into()).collect(),
                    picked: picked.unwrap_or(usize::MAX),
                    pick: std::rc::Rc::new(move |this, option, window, cx| {
                        this.pick_option(item, option, window, cx)
                    }),
                },
                cx,
            )
        })
    }

    /// A row that opens `page`, faint and still when it is not here yet.
    fn phone_page(
        &self,
        page: &'static Page,
        badge: Option<&'static str>,
        (first, last): (bool, bool),
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let opens = catalog::page(page.id).is_some();
        let row = self
            .phone_row(page.id, page.title, Some(page.summary), first, last)
            .children(badge.map(|badge| {
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .text_color(solid(self.look.palette.secondary))
                    .child(say(badge))
            }))
            .child(self.chevron().flex_none());
        if !opens {
            return row.opacity(0.5);
        }
        self.live(row, layer.live(), cx, move |this, window, cx| {
            this.open(Screen::Page(page), window, cx)
        })
    }

    fn phone_row(
        &self,
        id: &'static str,
        title: &'static str,
        detail: Option<&'static str>,
        first: bool,
        last: bool,
    ) -> Stateful<Div> {
        const { assert!(ROW >= TOUCH) };
        self.row(
            id,
            None,
            title,
            detail.map(SharedString::from),
            (first, last),
        )
        .min_h(px(ROW))
    }

    /// `rows` under their name.
    fn phone_section(&self, label: &'static str, rows: Vec<Stateful<Div>>) -> Div {
        div()
            .pt(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.phone_label(label))
            .child(self.phone_rows(rows))
    }

    pub(super) fn phone_label(&self, label: &'static str) -> Div {
        div()
            .px(px(2.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(solid(self.look.accent_text))
            .child(say(label))
    }

    fn phone_rows(&self, rows: Vec<Stateful<Div>>) -> Div {
        rows.into_iter()
            .enumerate()
            .fold(island(&self.look), |island, (ix, row)| {
                island
                    .when(ix > 0, |island| island.child(self.separator(ROW_PAD)))
                    .child(row)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Device, PHONE_GROUPS};
    use crate::catalog::GROUPS;

    #[test]
    fn the_session_says_which_device_this_is() {
        assert_eq!(Device::from_profile(Some("mobile")), Device::Phone);
        assert_eq!(Device::from_profile(Some("desktop")), Device::Pc);
        assert_eq!(Device::from_profile(None), Device::Pc);
    }

    #[test]
    fn width_never_makes_a_pc_a_phone_or_a_phone_a_pc() {
        assert!(!Device::Pc.two_panes(799.));
        assert!(Device::Pc.two_panes(800.));
        assert!(!Device::Phone.two_panes(360.));
        assert!(!Device::Phone.two_panes(1920.));
    }

    #[test]
    fn a_phone_reaches_every_page_from_one_group() {
        let pages = || GROUPS.iter().flat_map(|group| group.pages);
        for page in pages() {
            let groups = PHONE_GROUPS
                .iter()
                .filter(|group| group.holds(page))
                .count();
            assert_eq!(groups, 1, "{}", page.id);
        }
        for id in PHONE_GROUPS.iter().flat_map(|group| group.pages) {
            assert!(pages().any(|page| page.id == *id), "{id}");
        }
    }
}
