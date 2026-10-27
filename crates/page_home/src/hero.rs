//! The banner Home leads with: the album the newest listen is filed under, and the button that starts it.

use api::{QueueContext, TrackPage};
use components::format::{t, t_with};
use components::menus::{self, Picture, WithContextMenu as _};
use components::{Cover, IconButton, IconTone, PlayPauseButton, Scrim, icons, style};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div, linear_color_stop, linear_gradient, px, rems,
};
use store::{FavoritesModel, PlayerModel, QueueModel, actions};

use crate::data::{Play, Tile};

/// Upstream's default `hero_height`.
const HEIGHT: f32 = 300.;

pub(crate) fn hero(
    tile: &Tile,
    tracks: Option<&TrackPage>,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let Play::Album(id) = tile.play.clone() else {
        return div().into_any_element();
    };
    let radius = style::to_px(style::radius_xl(), window);
    let current = QueueModel::global(cx)
        .read(cx)
        .current()
        .is_some_and(|track| track.album_id == id);
    let playing = current && PlayerModel::global(cx).read(cx).is_playing();
    let keys: Vec<String> = tracks
        .map(|page| page.items.iter().map(|track| track.key.clone()).collect())
        .unwrap_or_default();
    let favorites = FavoritesModel::global(cx).read(cx);
    let loved = !keys.is_empty() && keys.iter().all(|key| favorites.is_favorite(key));
    let picture = Picture::new(tile.artwork.as_ref(), tile.pictured.clone());
    let title = tile.title.clone();
    v_flex()
        .id(tile.key.clone())
        .relative()
        .w_full()
        .flex_none()
        .h(px(HEIGHT))
        .justify_center()
        .gap_4()
        .p_12()
        .overflow_hidden()
        .rounded(radius)
        .bg(cx.theme().secondary)
        .child(
            Cover::new(tile.artwork.as_ref())
                .fill()
                .hq(true)
                .rounded(radius)
                .spot(picture.as_ref().map(Picture::spot))
                .scrim(Scrim {
                    foot: 0.5,
                    top: 0.,
                    reach: 1.,
                }),
        )
        // `from-black/95 via-black/60 to-black/20`, left to right, so the words sit on the dark side.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(radius)
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(style::black(0.95, cx), 0.),
                    linear_color_stop(style::black(0.2, cx), 1.),
                )),
        )
        .child(
            div()
                .relative()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().primary)
                .child(t("featured_album")),
        )
        .child(
            div()
                .relative()
                .text_size(rems(3.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(rems(3.5))
                .truncate()
                .child(title),
        )
        .when(!tile.subtitle.is_empty(), |hero| {
            hero.child(
                div()
                    .relative()
                    .max_w(rems(28.))
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(style::white(style::TEXT_SECONDARY, cx))
                    .truncate()
                    .child(t_with(
                        "by_artist_full",
                        &[("artist", tile.subtitle.to_string().into())],
                    )),
            )
        })
        .child(
            h_flex()
                .relative()
                .mt_4()
                .gap_4()
                .items_center()
                .child(
                    PlayPauseButton::new("home-hero-play")
                        .pill(true)
                        .word(t("start_listening"))
                        .playing(playing)
                        .on_click(move |_, _, cx| match current {
                            true => {
                                PlayerModel::global(cx).update(cx, |player, cx| player.toggle(cx))
                            }
                            false => actions::play_context(
                                QueueContext::Album { id: id.clone() },
                                Some(0),
                                cx,
                            ),
                        }),
                )
                .child(
                    IconButton::new("home-hero-favorite", icons::HEART)
                        .size(px(44.))
                        .tone(IconTone::Scrim)
                        .lit(loved)
                        .disabled(keys.is_empty())
                        .tooltip(match loved {
                            true => t("remove_from_favorites"),
                            false => t("add_to_favorites"),
                        })
                        .on_click(move |_, _, cx| {
                            FavoritesModel::global(cx).update(cx, |favorites, cx| {
                                for key in &keys {
                                    if favorites.is_favorite(key) == loved {
                                        favorites.set(key.clone(), !loved, cx);
                                    }
                                }
                            })
                        }),
                ),
        )
        .with_context_menu(menus::pictured(
            Some(menus::menu_for(tile.target.clone())),
            picture,
        ))
        .into_any_element()
}
