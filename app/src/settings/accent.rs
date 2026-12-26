//! The accent picker: any colour, from a field of saturation and brightness,
//! a hue strip or six hex digits. What is picked is a draft until Apply
//! writes it; Denial works out the colours of the desktop from it.

use std::rc::Rc;
use std::time::Instant;

use denial_look::{INSET, lerp_rgb, on};
use denial_look_gpui::input::press_anywhere;
use denial_look_gpui::{
    Icon, color, control_fill, control_radius, island_fill, say, shadow, solid,
};
use gpui::{
    Context, Div, ElementId, FocusHandle, Focusable, FontWeight, KeyDownEvent, Role, SharedString,
    Stateful, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use serde_json::json;

use super::color::{OnPad, Pad};
use super::parts::tap;
use super::phone_home::Device;
use super::{Dialog, Settings, bottom_inset};
use crate::denial;

/// The card on a PC, and what it keeps clear at its sides.
const CARD: f32 = 370.;
const CARD_PAD: f32 = 18.;
/// A phone's picker is a column of at most this, on a tablet too.
const COLUMN: f32 = 560.;
const HANDLE: f32 = 22.;
const STRIP: f32 = 16.;
/// A finger's height on every control of the phone's picker.
const FINGER: f32 = 44.;

/// The hue strip's colours, from end to end.
const HUES: [u32; 7] = [
    0xff_0000, 0xff_ff00, 0x00_ff00, 0x00_ffff, 0x00_00ff, 0xff_00ff, 0xff_0000,
];

/// A colour by hue, 0 to 360, and saturation and brightness, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsv {
    hue: f32,
    saturation: f32,
    value: f32,
}

impl Hsv {
    fn rgb(self) -> u32 {
        let sector = (self.hue / 60.).clamp(0., 6.);
        let channel = |offset: f32| {
            let at = (offset + sector) % 6.;
            let level = self.value * (1. - self.saturation * at.min(4. - at).clamp(0., 1.));
            (level * 255.).round() as u32
        };
        channel(5.) << 16 | channel(3.) << 8 | channel(1.)
    }

    /// `rgb`, with the hue of `before` where grey has none, and its
    /// saturation where black has none.
    fn of(rgb: u32, before: Self) -> Self {
        let [red, green, blue] = [16, 8, 0].map(|shift| (rgb >> shift & 0xff) as f32 / 255.);
        let most = red.max(green).max(blue);
        let span = most - red.min(green).min(blue);
        let hue = if span == 0. {
            before.hue
        } else if most == red {
            60. * ((green - blue) / span).rem_euclid(6.)
        } else if most == green {
            60. * ((blue - red) / span + 2.)
        } else {
            60. * ((red - green) / span + 4.)
        };
        Self {
            hue,
            saturation: if most == 0. {
                before.saturation
            } else {
                span / most
            },
            value: most,
        }
    }
}

/// Six hex digits, with or without `#`.
fn parse(text: &str) -> Option<u32> {
    let text = text.trim();
    let text = text.strip_prefix('#').unwrap_or(text);
    (text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(text, 16).ok())
        .flatten()
}

fn hex(rgb: u32) -> String {
    format!("#{rgb:06X}")
}

/// What is picked and not written yet.
#[derive(Clone)]
pub(super) struct Draft {
    hsv: Hsv,
    /// The colour as typed or as the handles make it.
    rgb: u32,
    /// The change on its way to Denial.
    saving: Option<u64>,
    /// Why Denial did not take the last one.
    refused: Option<SharedString>,
    field: FocusHandle,
    strip: FocusHandle,
    cancel: FocusHandle,
    apply: FocusHandle,
    /// Where the focus goes back to.
    opener: Option<FocusHandle>,
}

impl Draft {
    pub(super) fn saving(&self) -> bool {
        self.saving.is_some()
    }

    pub(super) fn opener(&self) -> Option<&FocusHandle> {
        self.opener.as_ref()
    }

    fn set(&mut self, hsv: Hsv) {
        self.hsv = Hsv {
            hue: hsv.hue.clamp(0., 360.),
            saturation: hsv.saturation.clamp(0., 1.),
            value: hsv.value.clamp(0., 1.),
        };
        self.rgb = self.hsv.rgb();
        self.refused = None;
    }

    fn type_in(&mut self, rgb: u32) {
        if rgb != self.rgb {
            self.hsv = Hsv::of(rgb, self.hsv);
            self.rgb = rgb;
            self.refused = None;
        }
    }
}

impl Settings {
    /// Opens the picker on the accent as it is now, whatever it comes from.
    pub(super) fn pick_accent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rgb = self.look.accent;
        let start = Hsv {
            hue: 0.,
            saturation: 0.,
            value: 0.,
        };
        let draft = Draft {
            hsv: Hsv::of(rgb, start),
            rgb,
            saving: None,
            refused: None,
            field: cx.focus_handle(),
            strip: cx.focus_handle(),
            cancel: cx.focus_handle(),
            apply: cx.focus_handle(),
            opener: window.focused(cx),
        };
        self.output_field
            .update(cx, |field, cx| field.set_text(hex(rgb), cx));
        window.focus(&draft.field, cx);
        self.show(Dialog::Accent(draft), cx);
    }

    pub(super) fn picking_accent(&self) -> bool {
        matches!(self.dialog.active(), Some(Dialog::Accent(_)))
    }

    /// The draft while it can change.
    fn accent_draft(&mut self) -> Option<&mut Draft> {
        if !self.picking_accent() {
            return None;
        }
        match self.dialog.shown_mut() {
            Some(Dialog::Accent(draft)) if !draft.saving() => Some(draft),
            _ => None,
        }
    }

    /// The handles moved: the hex digits follow.
    fn move_accent(&mut self, hsv: impl FnOnce(Hsv) -> Hsv, cx: &mut Context<Self>) {
        let Some(draft) = self.accent_draft() else {
            return;
        };
        draft.set(hsv(draft.hsv));
        let text = hex(draft.rgb);
        self.output_field
            .update(cx, |field, cx| field.set_text(text, cx));
        cx.notify();
    }

    /// The hex digits changed: the handles follow a whole colour.
    pub(super) fn typed_accent(&mut self, cx: &mut Context<Self>) {
        let typed = parse(self.output_field.read(cx).text());
        if let (Some(rgb), Some(draft)) = (typed, self.accent_draft()) {
            draft.type_in(rgb);
        }
        cx.notify();
    }

    /// Writes the draft. The picker stays until Denial answers.
    pub(super) fn apply_accent(&mut self, cx: &mut Context<Self>) {
        let typed = parse(self.output_field.read(cx).text());
        let answers = self.denial.document.is_some();
        let (Some(rgb), Some(draft)) = (typed, self.accent_draft()) else {
            return;
        };
        draft.type_in(rgb);
        draft.refused = (!answers).then(|| "Denial does not answer".into());
        self.sliding = None;
        cx.notify();
        if !answers {
            return;
        }
        let sent = self.change_numbered(
            "Custom accent colour",
            move |document| {
                denial::put(document, "appearance.accentSource", json!("custom"));
                denial::put(
                    document,
                    "appearance.customAccentColor",
                    json!(0xFF00_0000 | rgb),
                );
            },
            cx,
        );
        if let Some(draft) = self.accent_draft() {
            draft.saving = sent;
        }
    }

    /// Denial answered the change `id`: the picker closes, or says why it
    /// was refused and can be tried again.
    pub(super) fn accent_answered(
        &mut self,
        id: u64,
        refused: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if !self.picking_accent() {
            return;
        }
        let Some(Dialog::Accent(draft)) = self.dialog.shown_mut() else {
            return;
        };
        if draft.saving != Some(id) {
            return;
        }
        draft.saving = None;
        match refused {
            Some(said) => draft.refused = Some(say(said.to_owned())),
            None => {
                // The next render has the window to move the focus in.
                self.focus_next = draft.opener.clone().or(Some(self.focus_handle.clone()));
                self.close_dialog();
            }
        }
        cx.notify();
    }

    fn accent_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Accent(draft)) = self.dialog.active().cloned() else {
            return;
        };
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let shift = modifiers.shift;
        let key = event.keystroke.key.as_str();
        let on_field = draft.field.is_focused(window);
        let on_strip = draft.strip.is_focused(window);
        match key {
            "tab" => {
                let stops = [
                    draft.field.clone(),
                    draft.strip.clone(),
                    self.output_field.focus_handle(cx),
                    draft.cancel.clone(),
                    draft.apply.clone(),
                ];
                let last = stops.len() - 1;
                let next = match stops.iter().position(|stop| stop.is_focused(window)) {
                    Some(0) if shift => last,
                    Some(at) if shift => at - 1,
                    Some(at) if at < last => at + 1,
                    None if shift => last,
                    _ => 0,
                };
                window.focus(&stops[next], cx);
                cx.notify();
            }
            // A focused button is clicked by it, as by Space.
            "enter" if draft.cancel.is_focused(window) || draft.apply.is_focused(window) => return,
            "enter" => self.apply_accent(cx),
            "left" | "right" | "up" | "down" if on_field => {
                let step = if shift { 0.1 } else { 0.01 };
                self.move_accent(
                    |mut hsv| {
                        match key {
                            "left" => hsv.saturation -= step,
                            "right" => hsv.saturation += step,
                            "up" => hsv.value += step,
                            _ => hsv.value -= step,
                        }
                        hsv
                    },
                    cx,
                )
            }
            "left" | "right" | "home" | "end" if on_strip => {
                let step = if shift { 10. } else { 1. };
                self.move_accent(
                    |mut hsv| {
                        match key {
                            "left" => hsv.hue -= step,
                            "right" => hsv.hue += step,
                            "home" => hsv.hue = 0.,
                            _ => hsv.hue = 360.,
                        }
                        hsv
                    },
                    cx,
                )
            }
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    /// The picker over the whole window: a card in its middle on a PC, the
    /// screen itself on a phone.
    pub(super) fn accent_layer(
        &self,
        (width, height): (f32, f32),
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let Some(Dialog::Accent(draft)) = self.dialog.shown() else {
            return None;
        };
        let appear = self.dialog.progress(now);
        let phone = self.device == Device::Phone;
        let bottom = bottom_inset(self.keyboard.height(now));
        let layer = div().absolute().inset_0().occlude().opacity(appear);
        let wide = if phone {
            (width - 2. * INSET).min(COLUMN)
        } else {
            CARD.min(width - 16.)
        };
        // Inside the card's padding and border.
        let inside = if phone {
            wide
        } else {
            wide - 2. * CARD_PAD - 2.
        };
        let high = if phone { 240. } else { 178. };
        let body = div()
            .id("accent-body")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(self.accent_field(draft, inside, high, cx))
            .child(self.accent_strip(draft, inside, phone, cx))
            .child(self.accent_values(draft, phone, window, cx));
        let title = div()
            .flex_1()
            .text_size(px(18.))
            .font_weight(FontWeight::BOLD)
            .child(say("Accent colour"));
        let card = div()
            .id("accent-picker")
            .role(Role::Dialog)
            .aria_label(say("Accent colour"))
            .flex()
            .flex_col()
            .occlude()
            .on_key_down(cx.listener(Self::accent_key));
        Some(if phone {
            layer
                .bg(solid(self.look.palette.canvas))
                .flex()
                .justify_center()
                .child(
                    card.w(px(wide + 2. * INSET))
                        .h_full()
                        .px(px(INSET))
                        .pb(px(bottom))
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .pl(px(10.))
                                .py(px(4.))
                                .child(title)
                                .child(
                                    self.icon_button(
                                        "accent-close",
                                        Icon::Close,
                                        false,
                                        cx,
                                        |_, _, _| {},
                                    )
                                    .role(Role::Button)
                                    .aria_label(say("Close"))
                                    .cursor_pointer()
                                    .on_click(cx.listener(
                                        |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.dismiss(window, cx)
                                        },
                                    )),
                                ),
                        )
                        .child(body.flex_1())
                        .child(self.accent_answers(draft, true, cx)),
                )
        } else {
            // What is around the card is beside it, not around it: a drag that
            // ends out there is no click on it.
            let around = div()
                .id("accent-dim")
                .absolute()
                .inset_0()
                .bg(color(0x000000, 0.5))
                .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx)));
            layer.child(around).child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        card.w(px(wide))
                            .max_h(px(height - 16.))
                            .p(px(CARD_PAD))
                            .bg(island_fill(&self.look))
                            .rounded(px(self.look.group_radius()))
                            .border_1()
                            .border_color(color(self.look.palette.foreground, 0.15))
                            .shadow(shadow(&self.look))
                            .backdrop_blur(px(denial_look::floating::BACKDROP_BLUR))
                            .child(div().flex_none().flex().pb(px(12.)).child(title))
                            .child(body)
                            .child(self.accent_answers(draft, false, cx)),
                    ),
            )
        })
    }

    /// A handle over the point `at`, whole inside `width` by `height`.
    fn accent_handle(&self, at: (f32, f32), (width, height): (f32, f32), fill: u32) -> Div {
        let place = |fraction: f32, length: f32| {
            (fraction * length - HANDLE / 2.).clamp(0., length - HANDLE)
        };
        div()
            .absolute()
            .left(px(place(at.0, width)))
            .top(px(place(at.1, height)))
            .size(px(HANDLE))
            .rounded_full()
            .border_1()
            .border_color(color(0x000000, 0.6))
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .border(px(3.))
                    .border_color(solid(0xff_ffff))
                    .bg(solid(fill)),
            )
    }

    /// Room for the focus ring around what `handle` focuses.
    fn accent_stop(&self, id: &'static str, handle: &FocusHandle, radius: f32) -> Stateful<Div> {
        let ring = solid(self.look.palette.foreground);
        div()
            .id(id)
            .track_focus(handle)
            .tab_stop(true)
            .flex_none()
            .rounded(px(radius))
            .border_2()
            .border_color(color(self.look.palette.foreground, 0.))
            .focus_visible(move |stop| stop.border_color(ring))
    }

    /// Saturation from left to right, brightness from bottom to top.
    fn accent_field(
        &self,
        draft: &Draft,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let hsv = draft.hsv;
        let (width, high) = (width - 4., height - 4.);
        let pure = Hsv {
            saturation: 1.,
            value: 1.,
            ..hsv
        };
        let layer = || div().absolute().inset_0().rounded(px(10.));
        let on: OnPad = Rc::new(|this: &mut Settings, (x, y), _: Pad, cx: &mut Context<_>| {
            this.move_accent(
                |hsv| Hsv {
                    saturation: x,
                    value: 1. - y,
                    ..hsv
                },
                cx,
            )
        });
        self.accent_stop("accent-field", &draft.field, 12.)
            .role(Role::Slider)
            .aria_label(say("Saturation and brightness"))
            .aria_description(SharedString::from(format!(
                "{:.0}% saturation, {:.0}% brightness",
                hsv.saturation * 100.,
                hsv.value * 100.
            )))
            .aria_numeric_value((hsv.saturation * 100.).round().into())
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(high))
                    .cursor_crosshair()
                    .child(layer().bg(linear_gradient(
                        90.,
                        linear_color_stop(solid(0xff_ffff), 0.),
                        linear_color_stop(solid(pure.rgb()), 1.),
                    )))
                    .child(layer().bg(linear_gradient(
                        180.,
                        linear_color_stop(color(0x000000, 0.), 0.),
                        linear_color_stop(solid(0x000000), 1.),
                    )))
                    .child(self.accent_handle(
                        (hsv.saturation, 1. - hsv.value),
                        (width, high),
                        draft.rgb,
                    ))
                    .child(self.pad("accent-field-pad".into(), cx, on)),
            )
    }

    fn accent_strip(
        &self,
        draft: &Draft,
        width: f32,
        phone: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let hsv = draft.hsv;
        let (width, high) = (width - 4., if phone { FINGER } else { 28. });
        let hue = Hsv {
            saturation: 1.,
            value: 1.,
            ..hsv
        };
        let segments = HUES.windows(2).enumerate().map(|(ix, ends)| {
            div()
                .flex_1()
                .h_full()
                .when(ix == 0, |segment| segment.rounded_l(px(STRIP / 2.)))
                .when(ix + 2 == HUES.len(), |segment| {
                    segment.rounded_r(px(STRIP / 2.))
                })
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(solid(ends[0]), 0.),
                    linear_color_stop(solid(ends[1]), 1.),
                ))
        });
        let on: OnPad = Rc::new(|this: &mut Settings, (x, _), _: Pad, cx: &mut Context<_>| {
            this.move_accent(
                |hsv| Hsv {
                    hue: x * 360.,
                    ..hsv
                },
                cx,
            )
        });
        self.accent_stop("accent-hue", &draft.strip, 12.)
            .role(Role::Slider)
            .aria_label(say("Hue"))
            .aria_numeric_value(hsv.hue.round().into())
            .mt(px(8.))
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(high))
                    .cursor_pointer()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px((high - STRIP) / 2.))
                            .h(px(STRIP))
                            .flex()
                            .children(segments),
                    )
                    .child(self.accent_handle((hsv.hue / 360., 0.5), (width, high), hue.rgb()))
                    .child(self.pad("accent-hue-pad".into(), cx, on)),
            )
    }

    /// The digits, and the colour in use beside the picked one.
    fn accent_values(
        &self,
        draft: &Draft,
        phone: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let look = &self.look;
        let high = if phone { FINGER } else { 38. };
        let valid = parse(self.output_field.read(cx).text()).is_some();
        let ring = solid(if valid {
            look.palette.foreground
        } else {
            look.palette.error
        });
        let input = self.output_field.clone();
        // The field inside it has the focus; the ring goes around it all.
        let typing = input.focus_handle(cx).is_focused(window);
        let digits = press_anywhere(div().id("accent-hex"), &input)
            .flex_1()
            .min_w_0()
            .h(px(high))
            .flex()
            .items_center()
            .px(px(10.))
            .rounded(control_radius(look))
            .bg(control_fill(look))
            .border_2()
            .border_color(if valid && !typing {
                color(look.palette.foreground, 0.)
            } else {
                ring
            })
            .aria_label(say("Hex colour"))
            .child(div().flex_1().min_w_0().child(input));
        let half = |said: &'static str, rgb: u32| {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(solid(rgb))
                .text_color(solid(on(rgb)))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(say(said))
        };
        let radius = control_radius(look);
        let said = match (&draft.refused, valid) {
            (_, false) => Some(SharedString::from(say("Use six digits, 0–9 and A–F"))),
            (Some(refused), _) => Some(refused.clone()),
            _ => None,
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .pt(px(10.))
            .px(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(14.))
                            .text_color(solid(look.palette.secondary))
                            .child(say("Hex")),
                    )
                    .child(digits)
                    .child(
                        div()
                            .flex_none()
                            .w(px(140.))
                            .h(px(high))
                            .flex()
                            .child(half("Current", look.accent).rounded_l(radius))
                            .child(half("New", draft.rgb).rounded_r(radius)),
                    ),
            )
            // Its line is always there, so nothing moves when it is used.
            .child(
                div()
                    .min_h(px(24.))
                    .pt(px(5.))
                    .text_size(px(13.))
                    .text_color(solid(look.palette.error))
                    .children(said),
            )
    }

    fn accent_answers(&self, draft: &Draft, phone: bool, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let saving = draft.saving();
        let valid = parse(self.output_field.read(cx).text()).is_some();
        let ring = solid(look.palette.foreground);
        let button = |id: ElementId, said: &'static str, handle: &FocusHandle, live: bool| {
            div()
                .id(id)
                .track_focus(handle)
                .tab_stop(true)
                .role(Role::Button)
                .aria_label(say(said))
                .aria_disabled(!live)
                .h(px(if phone { FINGER } else { 40. }))
                .px(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(control_radius(look))
                .border_2()
                .border_color(color(look.palette.foreground, 0.))
                .focus_visible(move |button| button.border_color(ring))
                .font_weight(FontWeight::SEMIBOLD)
                .when(phone, |button| button.flex_1())
                .when(live, |button| button.cursor_pointer())
                .when(!live, |button| button.opacity(0.5))
                .child(say(said))
        };
        let (fill, ink) = (draft.rgb, on(draft.rgb));
        let under = solid(lerp_rgb(fill, ink, 0.12));
        let cancel = button("accent-cancel".into(), "Cancel", &draft.cancel, !saving)
            .bg(control_fill(look))
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.dismiss(window, cx)
            }));
        let live = valid && !saving;
        let apply = button(
            "accent-apply".into(),
            if saving { "Applying…" } else { "Apply" },
            &draft.apply,
            live,
        )
        .debug_selector(|| "accent-apply".into())
        .bg(solid(fill))
        .text_color(solid(ink))
        .when(live, |button| button.hover(move |button| button.bg(under)))
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.apply_accent(cx)
        }));
        div()
            .flex_none()
            .flex()
            .justify_end()
            .gap(px(8.))
            .pt(px(8.))
            .child(cancel)
            .child(apply)
    }

    /// Opens the picker from the swatches: a ring of hues around a plus.
    pub(super) fn any_accent(&self, picked: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        const DOTS: usize = 8;
        const DOT: f32 = 5.;
        let ink = self.look.palette.foreground;
        let accent = self.look.accent;
        let dots = (0..DOTS).map(|index| {
            let turn = index as f32 / DOTS as f32;
            let angle = turn * std::f32::consts::TAU;
            let hue = Hsv {
                hue: turn * 360.,
                saturation: 0.75,
                value: 0.95,
            };
            div()
                .absolute()
                .left(px(12. + 9.5 * angle.sin() - DOT / 2.))
                .top(px(12. - 9.5 * angle.cos() - DOT / 2.))
                .size(px(DOT))
                .rounded_full()
                .bg(solid(hue.rgb()))
        });
        const SAID: &str = "Choose any colour";
        let swatch = div()
            .id("any-accent")
            .debug_selector(|| "accent-any".into())
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(SAID)
            .size(px(28.))
            .rounded_full()
            .border_2()
            .border_color(color(ink, if picked { 1. } else { 0. }))
            .cursor_pointer()
            .focus_visible(move |swatch| swatch.border_color(solid(accent)))
            .child(
                div()
                    .relative()
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(dots)
                    .child(denial_look_gpui::icon(Icon::Plus, px(11.), solid(ink))),
            )
            .on_click(tap(cx, |this, window, cx| this.pick_accent(window, cx)));
        self.hinted(swatch, SAID)
    }
}

#[cfg(test)]
mod tests {
    use super::{HUES, Hsv, hex, parse};

    const BEFORE: Hsv = Hsv {
        hue: 210.,
        saturation: 0.4,
        value: 0.7,
    };

    #[test]
    fn every_colour_comes_back_from_its_handles() {
        for rgb in (0..0x100_0000).step_by(97).chain([0xff_ffff, 0, 0x53_c5db]) {
            assert_eq!(Hsv::of(rgb, BEFORE).rgb(), rgb, "{rgb:06x}");
        }
        for (ix, rgb) in HUES.into_iter().enumerate() {
            let hue = ix as f32 * 60.;
            let pure = Hsv {
                hue,
                saturation: 1.,
                value: 1.,
            };
            assert_eq!(pure.rgb(), rgb);
        }
    }

    #[test]
    fn grey_black_and_white_keep_the_hue() {
        for rgb in [0x80_8080, 0x00_0000, 0xff_ffff] {
            assert_eq!(Hsv::of(rgb, BEFORE).hue, BEFORE.hue);
        }
        assert_eq!(Hsv::of(0, BEFORE).saturation, BEFORE.saturation);
        assert_eq!(Hsv::of(0xff_ffff, BEFORE).saturation, 0.);
    }

    #[test]
    fn hex_is_six_digits_with_or_without_its_sign() {
        for text in ["#6B3F73", "6b3f73", " #6b3F73 "] {
            assert_eq!(parse(text), Some(0x6b_3f73));
        }
        for text in [
            "", "#", "#fff", "6B3F7", "6B3F733", "##6B3F73", "6B3F7G", "+B3F73",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(hex(0x00_0a0b), "#000A0B");
    }
}
