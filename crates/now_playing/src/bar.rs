//! The bar across the bottom: the one presentation that is always there.

use std::rc::Rc;

use components::format::{t, t_with};
use components::skin::{self, BarLayout};
use components::{
    IconButton, IconTone, Menu, MenuButton, MenuVariant, TransportMetrics, icons, lit_accent,
    menu_item, menus, style,
};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement as _, Pixels, Styled, Window, div, px,
    rems,
};
use store::layout::SheetTab;
use store::{Chrome, ConfigModel, SidePanel, SourcesModel, actions};

use crate::{BarRows, NowPlaying};

const UTILITY_GLYPH: Pixels = px(16.);
const TRANSPORT_WIDTH: Pixels = px(640.);
/// Material's surface-container: the text colour at 7% over the window.
const FLOATING_TINT: f32 = 0.07;

/// Below this a bar stacks: transport and seek on top, the track and its utilities under them.
const STACK_BELOW: Pixels = px(820.);
/// The compact transport's own width, which its column never squeezes: 36+40+40+40+36 and four 8px gaps, plus Material's slack.
const TRANSPORT_MIN: Pixels = px(232.);
/// The least an inline bar's title and seek share before the seek moves under the bar.
const INLINE_TRACK_MIN: Pixels = px(160.);
/// `components::volume_control`'s track width beside the mute glyph.
const LEVEL_SLIDER: Pixels = px(96.);
/// The volume control's own gap between its mute glyph and its track.
const LEVEL_GAP: Pixels = px(8.);
/// The thin seek row an inline bar adds under itself when its middle is too narrow.
const SEEK_ROW: Pixels = px(28.);
/// The bar's side padding and the gap between its columns, before scaling.
const EDGE: Pixels = px(16.);
/// The gap between an inline bar's five columns, before scaling.
const INLINE_GAP: Pixels = px(12.);

const LEVEL_NEEDS: Pixels = px(1200.);
const SHARE_NEEDS: Pixels = px(1080.);
const MINI_NEEDS: Pixels = px(980.);
const WIDE_TRANSPORT: f32 = 0.4;
const TIGHT_TRANSPORT: f32 = 0.32;

/// The utilities that may fold into the overflow, in the order they give way.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Folds {
    share: bool,
    mini: bool,
    lyrics: bool,
    queue: bool,
    level: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Rows {
    One,
    Two,
    SeekBelow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Plan {
    rows: Rows,
    /// What the transport column takes, which is the rest of what the title has to live on.
    transport: Pixels,
    shown: Folds,
    /// The dots beside the title; what it offers is on the block's own right-click either way.
    menu: bool,
}

/// What the bar is asked to hold besides its fixed parts.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    inline: bool,
    /// Whether the bar may grow a second row; the sheet's own bar has a fixed height and may not.
    stacks: bool,
    /// The buttons that never fold: the sheet, and devices, plugins and the mute glyph when present.
    fixed: usize,
    /// The heart, don't-recommend and dots an inline bar keeps beside its utilities.
    marks: usize,
    /// Which utilities are asked for at all; `level` is the slider beside the mute glyph.
    folds: Folds,
}

fn span(count: usize, button: Pixels, gap: Pixels) -> Pixels {
    match count {
        0 => px(0.),
        count => button * count + gap * (count - 1),
    }
}

/// How a bar `width` wide at `scale` lays itself out: rows, the transport column, and which utilities stay out of the overflow.
fn plan(width: Pixels, scale: f32, button: Pixels, wanted: Wanted) -> Plan {
    fit(width, scale, button, wanted).0
}

/// `plan`, and the room the utilities have left once all that could fold has; negative when they still overflow.
fn fit(width: Pixels, scale: f32, button: Pixels, wanted: Wanted) -> (Plan, Pixels) {
    let s = scale;
    let (pad, gap) = (EDGE * s, EDGE * s);
    let ruler = width / s;
    let share = match ruler >= LEVEL_NEEDS {
        true => WIDE_TRANSPORT,
        false => TIGHT_TRANSPORT,
    };
    let transport = (width * share).clamp(TRANSPORT_MIN * s, TRANSPORT_WIDTH * s);
    let stacked = wanted.stacks && ruler < STACK_BELOW;

    let side = |menu: bool| match (stacked, wanted.inline) {
        (true, _) => width - pad * 2. - gap - INLINE_TRACK_MIN * s,
        (false, false) => (width - pad * 2. - gap * 2. - transport) / 2.,
        (false, true) => {
            let marks = wanted.marks.saturating_sub(usize::from(!menu));
            width
                - pad * 2.
                - TRANSPORT_MIN * s
                - INLINE_GAP * s * 4.
                - px(2.)
                - span(marks, button, gap)
                - INLINE_TRACK_MIN * s
        }
    };
    let used = |shown: &Folds, menu: bool| {
        let optional = [shown.share, shown.mini, shown.lyrics, shown.queue]
            .into_iter()
            .filter(|on| *on)
            .count();
        let folded = !menu
            || [
                (wanted.folds.share, shown.share),
                (wanted.folds.mini, shown.mini),
                (wanted.folds.lyrics, shown.lyrics),
                (wanted.folds.queue, shown.queue),
            ]
            .into_iter()
            .any(|(asked, drawn)| asked && !drawn);
        let slider = match shown.level {
            true => LEVEL_SLIDER * s + LEVEL_GAP * s,
            false => px(0.),
        };
        span(wanted.fixed + optional + usize::from(folded), button, gap) + slider
    };

    // The old widths stay as ceilings, so a wide bar keeps the set it always had.
    let mut shown = Folds {
        level: wanted.folds.level && ruler >= LEVEL_NEEDS,
        share: wanted.folds.share && ruler >= SHARE_NEEDS,
        mini: wanted.folds.mini && ruler >= MINI_NEEDS,
        lyrics: wanted.folds.lyrics,
        queue: wanted.folds.queue,
    };
    let mut menu = ruler >= MINI_NEEDS;
    // A wide one-row bar keeps the set it always had, however its room measures.
    let settled = !stacked && ruler >= LEVEL_NEEDS;
    for step in 0..6 {
        if settled || used(&shown, menu) <= side(menu) {
            break;
        }
        match step {
            0 => shown.level = false,
            1 => shown.share = false,
            2 => shown.mini = false,
            // Only an inline bar keeps the dots in its own row, so only there does dropping them make room.
            3 if wanted.inline => menu = false,
            3 => {}
            4 => shown.lyrics = false,
            _ => shown.queue = false,
        }
    }

    let slack = side(menu) - used(&shown, menu);
    let rows = match (stacked, wanted.stacks && wanted.inline && slack < px(0.)) {
        (true, _) => Rows::Two,
        (false, true) => Rows::SeekBelow,
        (false, false) => Rows::One,
    };
    let plan = Plan {
        rows,
        transport,
        shown,
        menu,
    };
    (plan, slack)
}

// `bg-black/40` when something is painted behind the bar, `bg-black/60` when nothing is.
const SCRIM_OVER_ART: f32 = 0.4;
const SCRIM_PLAIN: f32 = 0.6;
// `bg-black/70`: the inline bar is darker over a bare window.
const SCRIM_INLINE: f32 = 0.7;
// `w-px h-5 bg-white/10`: the rules either side of an inline bar's middle.
const RULE: Pixels = px(20.);

impl NowPlaying {
    pub(crate) fn render_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.scale(cx);
        // Anything behind the window is worth seeing through the bar, including the cover's own light.
        let over_art = theme::ambient(cx).is_some() || {
            let config = ConfigModel::global(cx);
            let config = config.read(cx);
            let config = config.config();
            config.background.cover_art_background
                || !config.background.custom_background_path.is_empty()
        };
        let inline = skin::arrangement().bar == BarLayout::Inline;
        let scrim = match (over_art, inline) {
            (true, _) => SCRIM_OVER_ART,
            (false, true) => SCRIM_INLINE,
            (false, false) => SCRIM_PLAIN,
        };
        if theme::mobile::is_compact(cx) && self.presentation == crate::Presentation::Bar {
            return self.render_compact_bar(scrim, window, cx);
        }

        let skin = style::chrome();
        let floating = skin.pane_radius > px(0.);
        let room = components::measure::width(("player-bar", cx.entity_id()), window, cx);
        let pad = match floating {
            true => skin.pane_gap * 3.,
            false => px(0.),
        };
        self.bar_room = room.get(cx).unwrap_or(window.viewport_size().width - pad);
        let wanted = self.bar_wanted(inline, cx);
        let plan = plan(self.bar_room, scale, skin.round_button * scale, wanted);
        self.bar_menu = plan.menu;
        if self.presentation == crate::Presentation::Bar {
            let rows = BarRows {
                two: plan.rows == Rows::Two,
                seek_below: plan.rows == Rows::SeekBelow,
            };
            if cx.try_global::<BarRows>().copied() != Some(rows) {
                cx.set_global(rows);
                // The shell reads the bar's height, so it has to draw again when that changes.
                Chrome::global(cx).update(cx, |_, cx| cx.notify());
            }
        }

        let base = skin.player_height * scale;
        let height = base
            + rows_extra(
                plan.rows == Rows::Two,
                plan.rows == Rows::SeekBelow,
                scale,
                cx,
            );
        let frame = v_flex()
            .w_full()
            .h(height)
            .flex_shrink_0()
            .relative()
            // A skin with rounded panes floats the bar as one more card: Material's surface container.
            .when(floating, |bar| {
                bar.rounded(skin.pane_radius)
                    .bg(style::white(FLOATING_TINT, cx))
            })
            .when(!floating, |bar| {
                bar.border_t_1()
                    .border_color(style::white(style::BORDER_SOFT, cx))
                    .bg(style::black(scrim, cx))
            })
            .child(room.probe());
        let frame = match plan.rows {
            Rows::One => frame.child(self.bar_row(plan, wanted, true, window, cx)),
            Rows::SeekBelow => frame
                .child(self.bar_row(plan, wanted, false, window, cx))
                .child(
                    v_flex()
                        .w_full()
                        .h(SEEK_ROW * scale)
                        .flex_shrink_0()
                        .justify_center()
                        .px(rems(scale))
                        .children(self.seek.clone()),
                ),
            Rows::Two => frame
                .child(
                    v_flex()
                        .w_full()
                        .h(top_row(base, scale))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .gap(rems(0.5 * scale))
                        .child(self.transport(TransportMetrics::COMPACT.scaled(scale), true, cx))
                        .child(
                            div()
                                .w_full()
                                .max_w(TRANSPORT_WIDTH * scale)
                                .px(rems(scale))
                                .children(self.seek.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .items_center()
                        .gap(rems(scale))
                        .px(rems(scale))
                        .child(self.track_meta(window, cx))
                        .child(self.utilities(plan, wanted, window, cx)),
                ),
        };
        match floating {
            true => div()
                .w_full()
                .flex_shrink_0()
                .py(skin.pane_gap)
                .px(skin.pane_gap * 1.5)
                .child(frame)
                .into_any_element(),
            false => frame.into_any_element(),
        }
    }

    /// What the bar is asked to hold, from the preferences, the source and what is plugged in.
    fn bar_wanted(&self, inline: bool, cx: &App) -> Wanted {
        let prefs = &store::layout(cx).player;
        let plugins = self
            .quick
            .as_ref()
            .is_some_and(|(quick, _)| quick.read(cx).any());
        let devices = crate::devices::device_source(cx).is_some();
        let dislike = SourcesModel::global(cx)
            .read(cx)
            .capabilities()
            .dont_recommend;
        Wanted {
            inline,
            stacks: self.presentation == crate::Presentation::Bar,
            fixed: 1 + usize::from(plugins) + usize::from(devices) + usize::from(prefs.volume),
            marks: usize::from(prefs.favorite) + usize::from(dislike) + 1,
            folds: Folds {
                share: true,
                mini: cfg!(not(target_os = "android")),
                lyrics: prefs.lyrics,
                queue: prefs.queue,
                level: prefs.volume,
            },
        }
    }

    /// One row of a bar: the transport, track and utilities side by side, with or without its own seek.
    fn bar_row(
        &mut self,
        plan: Plan,
        wanted: Wanted,
        seek: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let scale = self.scale(cx);
        let inline = wanted.inline;
        h_flex()
            .w_full()
            // The frame's top border takes a pixel of this, so the row may give it up.
            .h(style::chrome().player_height * scale)
            // `px-4`, and `gap-4` or the inline bar's `gap-3`, at the bar's scale.
            .px(rems(scale))
            .map(|bar| match inline {
                true => bar.items_center().gap(rems(0.75 * scale)),
                false => bar.justify_between().gap(rems(scale)),
            })
            .when(inline, |bar| {
                let ink = style::white(style::BORDER, cx);
                let rule = || div().w(px(1.)).h(RULE * scale).flex_shrink_0().bg(ink);
                bar.child(div().flex_shrink_0().child(self.transport(
                    TransportMetrics::COMPACT.scaled(scale),
                    true,
                    cx,
                )))
                .child(rule())
                .child(self.track_inline(seek, window, cx))
                .child(rule())
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(rems(0.5 * scale))
                        .child(self.bar_marks(cx))
                        .child(self.utilities(plan, wanted, window, cx)),
                )
            })
            .when(!inline, |bar| {
                bar.child(self.track_meta(window, cx))
                    .child(
                        v_flex()
                            .w(plan.transport)
                            // Past this the seek bar sprawls and the title beside it starves.
                            .max_w(TRANSPORT_WIDTH * scale)
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .gap(rems(0.5 * scale))
                            .child(self.transport(
                                TransportMetrics::COMPACT.scaled(scale),
                                true,
                                cx,
                            ))
                            .children(self.seek.clone()),
                    )
                    .child(self.utilities(plan, wanted, window, cx))
            })
    }

    /// Open or close a panel from the bar, or switch the sheet bar's own tab.
    fn show_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        self.devices_open = false;
        if self.presentation == crate::Presentation::SheetBar {
            let tab = match panel {
                SidePanel::Lyrics => SheetTab::Lyrics,
                _ => SheetTab::Queue,
            };
            self.set_tab(tab, cx);
            return;
        }
        Chrome::global(cx).update(cx, |chrome, cx| chrome.toggle_panel(panel, cx));
    }

    /// The right end of the bar: level, the two panels, where else it can play, and the two sizes.
    fn utilities(
        &self,
        plan: Plan,
        wanted: Wanted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sheet_bar = self.presentation == crate::Presentation::SheetBar;
        let panel = if sheet_bar {
            match self.tab {
                SheetTab::Lyrics => Some(SidePanel::Lyrics),
                SheetTab::Queue => Some(SidePanel::Queue),
                _ => None,
            }
        } else {
            Chrome::global(cx).read(cx).panel()
        };
        let scale = self.scale(cx);
        let accent = lit_accent(window, cx);
        let queued = panel == Some(SidePanel::Queue);
        let lyrical = panel == Some(SidePanel::Lyrics);

        h_flex()
            // The same weight the meta block carries, so the transport between them is centred.
            .map(
                |row| match (plan.rows == Rows::Two, skin::arrangement().bar) {
                    (true, _) => row.flex_shrink_0(),
                    (false, BarLayout::Split) => row.flex_1().min_w_0(),
                    (false, BarLayout::Inline) => row.flex_shrink_0(),
                },
            )
            .gap(rems(scale))
            .justify_end()
            .when(wanted.folds.level, |row| {
                row.child(self.volume_control(plan.shown.level, cx))
            })
            .when(wanted.folds.queue && plan.shown.queue, |row| {
                row.child(
                    utility("bar-queue", icons::LIST, scale)
                        .toggled(queued)
                        .accent(accent)
                        .tooltip(t("up_next"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_panel(SidePanel::Queue, cx);
                        })),
                )
            })
            .when(wanted.folds.lyrics && plan.shown.lyrics, |row| {
                row.child(
                    utility("bar-lyrics", icons::LYRICS, scale)
                        .toggled(lyrical)
                        .accent(accent)
                        .tooltip(t("lyrics"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_panel(SidePanel::Lyrics, cx);
                        })),
                )
            })
            .children(
                self.quick
                    .as_ref()
                    .map(|(quick, _)| quick.clone())
                    .filter(|quick| quick.read(cx).any()),
            )
            .children(self.devices_button(accent, cx))
            .when(plan.shown.share, |row| {
                row.child(
                    self.share_mark("bar-share", cx)
                        .size(style::chrome().round_button * scale, UTILITY_GLYPH * scale),
                )
            })
            // The mini player is a second window, and Android has only the one.
            .when(plan.shown.mini && cfg!(not(target_os = "android")), |row| {
                row.child(
                    utility("bar-mini", icons::COLLAPSE, scale)
                        .tooltip(t("mini_player"))
                        .on_click(|_, _, cx| crate::open_mini(cx)),
                )
            })
            .children(self.overflow(plan, wanted, scale, cx))
            .child(
                utility("bar-sheet", icons::EXPAND, scale)
                    .tooltip(t("now_playing"))
                    .on_click(|_, _, cx| {
                        Chrome::global(cx).update(cx, |chrome, cx| chrome.toggle_sheet(cx))
                    }),
            )
    }
}

impl NowPlaying {
    /// One menu holding what the bar's narrow width dropped: the panels, share, the mini player and the track's own menu.
    fn overflow(
        &self,
        plan: Plan,
        wanted: Wanted,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Option<MenuButton> {
        let share = wanted.folds.share && !plan.shown.share;
        let mini = wanted.folds.mini && !plan.shown.mini;
        let queue = wanted.folds.queue && !plan.shown.queue;
        let lyrics = wanted.folds.lyrics && !plan.shown.lyrics;
        let menu = !plan.menu;
        if !(share || mini || queue || lyrics || menu) {
            return None;
        }
        let track = self.track(cx)?;
        let key = track.key.clone();
        let target = crate::meta::track_target(&track);
        let owner = cx.entity().downgrade();
        let label = match menu {
            true => t_with("more_actions_for", &[("name", track.title.clone().into())]),
            false => t("more_options"),
        };
        let menu_items: Menu = Rc::new(
            move |popup: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
                let mut popup = popup;
                let mut any = false;
                if queue {
                    let owner = owner.clone();
                    popup = popup.item(
                        menu_item(t("up_next"), Some(icons::LIST))
                            .on_click(move |_, _, cx| {
                                owner
                                    .update(cx, |this, cx| this.show_panel(SidePanel::Queue, cx))
                                    .ok();
                            })
                            .build(cx),
                    );
                    any = true;
                }
                if lyrics {
                    let owner = owner.clone();
                    popup = popup.item(
                        menu_item(t("lyrics"), Some(icons::LYRICS))
                            .on_click(move |_, _, cx| {
                                owner
                                    .update(cx, |this, cx| this.show_panel(SidePanel::Lyrics, cx))
                                    .ok();
                            })
                            .build(cx),
                    );
                    any = true;
                }
                if share {
                    let key = key.clone();
                    popup = popup.item(
                        menu_item(t("share"), Some(icons::SHARE))
                            .on_click(move |_, _, cx| actions::share_track(key.clone(), cx))
                            .build(cx),
                    );
                    any = true;
                }
                if mini && cfg!(not(target_os = "android")) {
                    popup = popup.item(
                        menu_item(t("mini_player"), Some(icons::COLLAPSE))
                            .on_click(|_, _, cx| crate::open_mini(cx))
                            .build(cx),
                    );
                    any = true;
                }
                if menu {
                    if any {
                        popup = popup.separator();
                    }
                    popup = menus::build(target.clone(), popup, window, cx);
                }
                popup
            },
        );
        Some(
            MenuButton::new("bar-overflow", menu_items)
                .label(label)
                .variant(MenuVariant::Icon {
                    size: style::chrome().round_button * scale,
                    glyph: UTILITY_GLYPH * scale,
                    tone: IconTone::Quiet,
                }),
        )
    }

    /// Whether the title's own dots button still fits, as the last plan of the bar's width settled it.
    pub(crate) fn menu_fits(&self) -> bool {
        self.bar_menu
    }
}

/// The shape every button at the right end of the bar takes.
pub(crate) fn utility(id: &'static str, glyph: &'static str, scale: f32) -> IconButton {
    IconButton::new(id, glyph)
        .size(style::chrome().round_button * scale)
        .glyph(UTILITY_GLYPH * scale)
}

/// The shape and glyph size of one bar-slot button, for a package contributing another.
pub fn utility_metrics(cx: &App) -> (Pixels, Pixels) {
    let scale = store::layout(cx).player.size.scale();
    (style::chrome().round_button * scale, UTILITY_GLYPH * scale)
}

/// A stacked bar's top row: the compact transport, its gap and the seek under it.
const TWO_TOP: Pixels = px(72.);

/// The stacked bar's top row, never shorter than the skin's own bar.
fn top_row(base: Pixels, scale: f32) -> Pixels {
    base.max(TWO_TOP * scale)
}

/// What a stacked bar's second row and a seek moved under the bar add to its one-row height.
fn rows_extra(two: bool, seek_below: bool, scale: f32, cx: &App) -> Pixels {
    let second = match two {
        true => {
            let base = style::chrome().player_height * scale;
            top_row(base, scale) - base + crate::meta::cover_size(scale, cx) + px(16.) * scale
        }
        false => px(0.),
    };
    let seek = match seek_below {
        true => SEEK_ROW * scale,
        false => px(0.),
    };
    second + seek
}

/// The bar owns its height; the shell does not have to guess it.
pub fn bar_height(cx: &App) -> Pixels {
    if theme::mobile::is_compact(cx) {
        return crate::phone::BAR_HEIGHT;
    }
    let scale = store::layout(cx).player.size.scale();
    let rows = cx.try_global::<BarRows>().copied().unwrap_or_default();
    style::chrome().player_height * scale + rows_extra(rows.two, rows.seek_below, scale, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON: Pixels = px(36.);

    fn wanted(inline: bool, fixed: usize, level: bool) -> Wanted {
        Wanted {
            inline,
            stacks: true,
            fixed,
            marks: 3,
            folds: Folds {
                share: true,
                mini: true,
                lyrics: true,
                queue: true,
                level,
            },
        }
    }

    #[test]
    fn a_short_skin_s_top_row_holds_transport_and_seek() {
        assert_eq!(top_row(px(64.), 1.), px(72.));
    }

    #[test]
    fn a_tall_skin_keeps_its_own_height() {
        assert_eq!(top_row(px(96.), 1.), px(96.));
    }

    #[test]
    fn the_top_row_scales() {
        assert_eq!(top_row(px(64.), 1.25), px(90.));
    }

    #[test]
    fn a_wide_window_keeps_the_whole_bar() {
        let (plan, slack) = fit(px(1500.), 1., BUTTON, wanted(false, 2, true));
        assert_eq!(plan.rows, Rows::One);
        assert!(plan.shown.level && plan.shown.share && plan.shown.mini && plan.menu);
        assert!(plan.shown.lyrics && plan.shown.queue && slack >= px(0.));
        assert_eq!(plan.transport, px(600.));
    }

    #[test]
    fn a_wide_window_keeps_today_s_set_at_1400() {
        let plan = plan(px(1400.), 1., BUTTON, wanted(false, 2, true));
        assert_eq!(plan.rows, Rows::One);
        assert!(plan.shown.level && plan.shown.share && plan.shown.mini && plan.menu);
        assert_eq!(plan.transport, px(560.));
    }

    #[test]
    fn the_sheets_own_bar_never_grows_a_second_row() {
        let mut ask = wanted(true, 6, true);
        ask.stacks = false;
        assert_eq!(plan(px(600.), 1., BUTTON, ask).rows, Rows::One);
    }

    #[test]
    fn the_level_is_the_first_thing_the_title_takes_back() {
        let plan = plan(px(1100.), 1., BUTTON, wanted(false, 2, true));
        assert!(!plan.shown.level);
        assert!(plan.shown.share && plan.shown.mini && plan.menu);
        assert_eq!(plan.transport, px(1100. * TIGHT_TRANSPORT));
    }

    #[test]
    fn a_narrow_window_keeps_only_what_the_bar_cannot_do_without() {
        let plan = plan(px(924.), 1., BUTTON, wanted(false, 2, true));
        assert_eq!(plan.rows, Rows::One);
        assert!(!plan.shown.level && !plan.shown.share && !plan.shown.mini && !plan.menu);
    }

    #[test]
    fn the_utilities_fold_before_they_overlap_the_transport() {
        let (plan, slack) = fit(px(1000.), 1., BUTTON, wanted(false, 3, true));
        assert_eq!(plan.rows, Rows::One);
        assert!(!plan.shown.mini && slack >= px(0.));
    }

    #[test]
    fn a_window_under_the_stacking_width_draws_two_rows() {
        let (plan, slack) = fit(px(720.), 1., BUTTON, wanted(false, 3, true));
        assert_eq!(plan.rows, Rows::Two);
        assert!(slack >= px(0.));
        let (inline, slack) = fit(px(720.), 1., BUTTON, wanted(true, 3, true));
        assert_eq!(inline.rows, Rows::Two);
        assert!(slack >= px(0.));
    }

    #[test]
    fn an_inline_bar_keeps_its_title_or_moves_the_seek_under_it() {
        let (plan, slack) = fit(px(900.), 1., BUTTON, wanted(true, 3, true));
        assert_ne!(plan.rows, Rows::Two);
        assert!(plan.rows == Rows::SeekBelow || slack >= px(0.));
    }

    #[test]
    fn an_inline_bar_that_cannot_fit_moves_the_seek_under_it() {
        let (plan, slack) = fit(px(830.), 1., BUTTON, wanted(true, 6, true));
        assert!(slack < px(0.));
        assert_eq!(plan.rows, Rows::SeekBelow);
    }

    #[test]
    fn the_transport_never_gets_squeezed_below_its_own_width() {
        let plan = plan(px(696.), 1., BUTTON, wanted(false, 3, true));
        assert!(plan.transport >= TRANSPORT_MIN);
    }

    #[test]
    fn the_transport_never_takes_more_of_a_narrow_window_than_a_wide_one() {
        let narrow = plan(px(924.), 1., BUTTON, wanted(false, 2, true));
        let wide = plan(px(1400.), 1., BUTTON, wanted(false, 2, true));
        assert!(narrow.transport < wide.transport);
    }

    #[test]
    fn the_transport_never_outgrows_its_cap() {
        let large = store::layout::PlayerSize::Large.scale();
        for scale in [1., large] {
            for width in [400., 696., 820., 1000., 1400., 2400.] {
                let plan = plan(px(width), scale, BUTTON * scale, wanted(false, 3, true));
                assert!(plan.transport <= TRANSPORT_WIDTH * scale);
            }
        }
    }

    #[test]
    fn a_larger_bar_gives_up_its_extras_before_crowding_the_title() {
        let large = store::layout::PlayerSize::Large.scale();
        let plan = plan(px(1200.), large, BUTTON * large, wanted(false, 2, true));
        assert!(!plan.shown.level && !plan.shown.share && !plan.shown.mini && !plan.menu);
    }
}
