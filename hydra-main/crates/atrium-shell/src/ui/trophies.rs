//! Phase 9 — Unified Achievements & Trophies Modal, Souvenirs Gallery, and
//! Non-Intrusive Top-Right Achievement Unlock Toast.

use std::path::PathBuf;

use gpui::{
    Context, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, div, img,
};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

const TROPHY_FILTERS: [(&str, &str); 7] = [
    ("all", "All"),
    ("steam", "Steam"),
    ("epic", "Epic"),
    ("retroachievements", "Retro"),
    ("rpcs3", "RPCS3"),
    ("shadps4", "shadPS4"),
    ("souvenirs", "Souvenirs"),
];

fn format_platform_label(plat: &str) -> &'static str {
    match plat.to_ascii_lowercase().as_str() {
        "steam" => "Steam",
        "epic" => "Epic",
        "retroachievements" | "retro" => "RetroAchievements",
        "rpcs3" => "RPCS3",
        "shadps4" => "shadPS4",
        _ => "Console",
    }
}

fn friendly_game_title(game_key: &str) -> String {
    if let Some(rest) = game_key.split_once(':').map(|(_, r)| r) {
        if let Some((_, name)) = rest.split_once(':') {
            return name.to_string();
        }
        return rest.to_string();
    }
    game_key.to_string()
}

fn format_relative_ts(ts_opt: Option<i64>) -> String {
    let Some(ts) = ts_opt else {
        return "Recently".to_string();
    };
    let now = atrium_db::now_unix_secs();
    let delta = (now - ts).max(0);
    if delta < 60 {
        "Just now".to_string()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else {
        format!("{}d ago", delta / 86_400)
    }
}

impl AtriumShellView {
    pub(crate) fn render_trophies_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_filter = self.trophies_platform_filter.as_str();
        let is_souvenirs_tab = active_filter == "souvenirs";

        let total_unlocked: u32 = self
            .achievement_summaries
            .iter()
            .map(|x| x.unlocked_count)
            .sum();
        let total_all: u32 = self
            .achievement_summaries
            .iter()
            .map(|x| x.total_count)
            .sum();

        let filtered_summaries: Vec<_> = self
            .achievement_summaries
            .iter()
            .filter(|sum| {
                active_filter == "all" || sum.platform.eq_ignore_ascii_case(active_filter)
            })
            .cloned()
            .collect();

        let filtered_rows: Vec<_> = self
            .all_achievements
            .iter()
            .filter(|a| active_filter == "all" || a.platform.eq_ignore_ascii_case(active_filter))
            .take(40)
            .cloned()
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.px(32.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(980.0))
                    .max_w(gpui::relative(0.94))
                    .max_h(s.px(820.0))
                    .p(s.px(28.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(16.0))
                    // Header
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(theme::icon_svg("star", s.px(26.0), true))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(2.0))
                                            .child(
                                                s.title_page(div())
                                                    .child("TROPHIES & SOUVENIRS"),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .child(if total_all > 0 {
                                                        format!(
                                                            "{total_unlocked} / {total_all} unlocked across {} game(s)  •  {} souvenir(s)",
                                                            self.achievement_summaries.len(),
                                                            self.souvenirs.len()
                                                        )
                                                    } else {
                                                        "Unified Steam, Epic, RetroAchievements, RPCS3 & shadPS4 progress".to_string()
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(8.0))
                                    .child(
                                        components::primary_pill_button(
                                            "Sync All",
                                            Some("refresh"),
                                            false,
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.sync_all_achievements_async(cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Capture Souvenir",
                                            Some("camera"),
                                            false,
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.capture_souvenir_async(cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Close", None, false, s, opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.close_trophies_modal(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Platform Filter Tabs
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(s.px(8.0))
                            .children(TROPHY_FILTERS.into_iter().map(|(key, label)| {
                                let active = self.trophies_platform_filter == key;
                                let base = if active {
                                    div()
                                        .bg(theme::text_primary())
                                        .text_color(gpui::rgb(theme::BG_BASE))
                                } else {
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .text_color(theme::text_secondary())
                                };
                                base.px(s.px(16.0))
                                    .py(s.px(6.0))
                                    .rounded(s.r_pill())
                                    .text_size(s.px(13.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.trophies_platform_filter = key.to_string();
                                            cx.notify();
                                        }),
                                    )
                                    .child(label)
                            })),
                    )
                    // Content
                    .child(
                        div()
                            .id("trophies-unified-scroll")
                            .flex_1()
                            .min_h(s.px(220.0))
                            .max_h(s.px(560.0))
                            .overflow_y_scroll()
                            .pr(s.px(6.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(12.0))
                            .child(if is_souvenirs_tab {
                                self.render_souvenirs_grid(s, opaque, cx).into_any_element()
                            } else if filtered_summaries.is_empty() && filtered_rows.is_empty() {
                                components::empty_state_card(
                                    "star",
                                    "No Achievements Synced Yet",
                                    "Link Steam, Epic, or RetroAchievements in Settings → Accounts, or launch a RPCS3/shadPS4 title, then press Sync All.",
                                    s,
                                    opaque,
                                )
                                .into_any_element()
                            } else {
                                div()
                                    .w_full()
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(12.0))
                                    .children(filtered_summaries.into_iter().map(|sum| {
                                        let pct = if sum.total_count > 0 {
                                            (sum.unlocked_count as f32 / sum.total_count as f32)
                                                .clamp(0.0, 1.0)
                                        } else {
                                            0.0
                                        };
                                        let display_title = self
                                            .library_items
                                            .iter()
                                            .find(|it| it.id == sum.game_key)
                                            .map(|it| it.title.clone())
                                            .unwrap_or_else(|| friendly_game_title(&sum.game_key));
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .w_full()
                                            .flex_none()
                                            .px(s.px(20.0))
                                            .py(s.px(14.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(8.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(s.px(12.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(10.0))
                                                            .child(
                                                                s.title_card(div())
                                                                    .truncate()
                                                                    .child(display_title),
                                                            )
                                                            .child(components::badge_pill(
                                                                format_platform_label(
                                                                    &sum.platform,
                                                                ),
                                                                false,
                                                                s,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(s.px(13.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .font_features(theme::tabular_nums())
                                                            .text_color(theme::text_primary())
                                                            .child(format!(
                                                                "{} / {}",
                                                                sum.unlocked_count, sum.total_count
                                                            )),
                                                    ),
                                            )
                                            .child(components::monochrome_progress_bar(
                                                pct, 5.0, s,
                                            ))
                                    }))
                                    .when(!filtered_rows.is_empty(), |d| {
                                        d.child(
                                            s.micro_label(div())
                                                .pt(s.px(6.0))
                                                .child("RECENT & UNLOCKED"),
                                        )
                                        .children(filtered_rows.into_iter().map(|a| {
                                            components::glass_surface(GlassVariant::Inset, s, opaque)
                                                .w_full()
                                                .flex_none()
                                                .px(s.px(16.0))
                                                .py(s.px(10.0))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap(s.px(12.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(s.px(10.0))
                                                        .child(theme::icon_svg(
                                                            if a.unlocked {
                                                                "check-circle"
                                                            } else {
                                                                "star"
                                                            },
                                                            s.px(16.0),
                                                            a.unlocked,
                                                        ))
                                                        .child(
                                                            div()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(s.px(1.0))
                                                                .child(
                                                                    div()
                                                                        .truncate()
                                                                        .text_size(s.px(14.0))
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(if a.unlocked {
                                                                            theme::text_primary()
                                                                        } else {
                                                                            theme::text_secondary()
                                                                        })
                                                                        .child(a.title),
                                                                )
                                                                .when(
                                                                    !a.description.is_empty(),
                                                                    |dd| {
                                                                        dd.child(
                                                                            s.caption_meta(div())
                                                                                .truncate()
                                                                                .child(
                                                                                    a.description,
                                                                                ),
                                                                        )
                                                                    },
                                                                ),
                                                        ),
                                                )
                                                .child(components::badge_pill(
                                                    if a.unlocked {
                                                        "Unlocked"
                                                    } else {
                                                        "Locked"
                                                    },
                                                    a.unlocked,
                                                    s,
                                                ))
                                        }))
                                    })
                                    .into_any_element()
                            }),
                    ),
            )
    }

    fn render_souvenirs_grid(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.souvenirs.is_empty() {
            return components::empty_state_card(
                "camera",
                "No Souvenirs Captured Yet",
                "Press F12 or Capture Souvenir at any time — achievement unlocks also save automatic screenshots here.",
                s,
                opaque,
            )
            .into_any_element();
        }
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(s.gutter_sm())
            .children(self.souvenirs.chunks(3).map(|row| {
                let pad = 3usize.saturating_sub(row.len());
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(row.iter().map(|sv| {
                        let del_id = sv.id;
                        let p = PathBuf::from(&sv.image_path);
                        let img_el = if p.is_file() {
                            img(ImageSource::from(p))
                                .w_full()
                                .h(s.px(150.0))
                                .rounded(s.r_tag())
                                .object_fit(ObjectFit::Cover)
                                .into_any_element()
                        } else {
                            div()
                                .w_full()
                                .h(s.px(150.0))
                                .rounded(s.r_tag())
                                .bg(theme::surface_inset())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(theme::icon_svg("camera", s.px(28.0), false))
                                .into_any_element()
                        };
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .p(s.px(12.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .child(img_el)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(8.0))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(s.px(14.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::text_primary())
                                                    .child(sv.title.clone()),
                                            )
                                            .child(s.caption_meta(div()).child(format!(
                                                "{}  •  {}",
                                                friendly_game_title(&sv.game_key),
                                                format_relative_ts(Some(sv.captured_at))
                                            ))),
                                    )
                                    .when(del_id.is_some(), |d| {
                                        let id_val = del_id.unwrap_or_default();
                                        d.child(
                                            components::glass_pill_button(
                                                "Delete", None, false, s, opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.delete_souvenir_async(id_val, cx);
                                                }),
                                            ),
                                        )
                                    }),
                            )
                    }))
                    .children((0..pad).map(|_| div().flex_1().min_w_0().into_any_element()))
            }))
            .into_any_element()
    }

    pub(crate) fn render_achievement_unlock_toast(
        &self,
        payload: &atrium_shell::tvd_client::UnlockEventPayload,
        s: Scale,
        opaque: bool,
    ) -> impl IntoElement {
        div()
            .absolute()
            .top(s.px(28.0))
            .right(s.px(32.0))
            .w(s.px(390.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .p(s.px(18.0))
                    .border_1()
                    .border_color(theme::border_sheen())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .w(s.px(44.0))
                            .h(s.px(44.0))
                            .flex_none()
                            .rounded(s.r_pill())
                            .bg(theme::surface_elevated(opaque))
                            .border_1()
                            .border_color(theme::border_card())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(theme::icon_svg("star", s.px(22.0), true)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(s.px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(8.0))
                                    .child(s.micro_label(div()).child("ACHIEVEMENT UNLOCKED"))
                                    .child(components::badge_pill(
                                        format_platform_label(&payload.platform),
                                        false,
                                        s,
                                    )),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child(payload.title.clone()),
                            )
                            .when(!payload.description.is_empty(), |d| {
                                d.child(
                                    s.caption_meta(div())
                                        .truncate()
                                        .child(payload.description.clone()),
                                )
                            })
                            .when(payload.souvenir_path.is_some(), |d| {
                                d.child(
                                    div()
                                        .pt(s.px(2.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(6.0))
                                        .child(theme::icon_svg("camera", s.px(12.0), true))
                                        .child(s.micro_label(div()).child("SOUVENIR SAVED")),
                                )
                            }),
                    ),
            )
    }
}
