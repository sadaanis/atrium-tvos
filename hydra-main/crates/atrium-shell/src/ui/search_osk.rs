//! Screen 18a — Global Search & Console OSK (matched to Reference `b2900e57`).
//!
//! Fixes:
//! - Searches real `self.library_items`, live `self.store_catalog`, and Settings categories.
//! - Fixed 4-column track row (`0..4` with empty spacer divs for missing slots) so 1 match
//!   stays strictly 1/4 width left-aligned — NEVER stretches across the entire screen!

use std::time::Instant;

use atrium_shell::router::{SettingsCategory, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

const OSK_ROWS: &[&[&str]] = &[
    &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    &["A", "S", "D", "F", "G", "H", "J", "K", "L"],
    &["Shift", "Z", "X", "C", "V", "B", "N", "M", "Backspace"],
    &["123", "Space", "Search"],
];

enum SearchHit {
    Library {
        idx: usize,
        title: String,
        subtitle: String,
        cover_key: Option<String>,
        icon: &'static str,
    },
    Store {
        idx: usize,
        title: String,
        subtitle: String,
        cover_key: Option<String>,
        icon: &'static str,
    },
    Setting {
        cat: SettingsCategory,
        cat_idx: usize,
        title: &'static str,
        icon: &'static str,
    },
}

impl AtriumShellView {
    pub(crate) fn render_global_search(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let query_lower = self.search_query.to_ascii_lowercase();
        let filters = ["All", "Games", "Apps", "Media", "Settings"];

        let mut hits: Vec<SearchHit> = Vec::new();
        if self.search_filter_idx != 4 {
            for (idx, item) in self.library_items.iter().enumerate() {
                if query_lower.is_empty() || item.title.to_ascii_lowercase().contains(&query_lower)
                {
                    let is_app = item.source == atrium_shell::library_scanner::SourceKind::Flathub;
                    let include = match self.search_filter_idx {
                        1 => !is_app,
                        2 => is_app,
                        _ => true,
                    };
                    if include {
                        hits.push(SearchHit::Library {
                            idx,
                            title: item.title.clone(),
                            subtitle: format!("{}  •  Installed", item.source.label()),
                            cover_key: item.cover_key.clone(),
                            icon: item.source.icon_name(),
                        });
                    }
                }
                if hits.len() >= 4 {
                    break;
                }
            }
            if hits.len() < 4 {
                for (idx, st) in self.store_catalog.iter().enumerate() {
                    if query_lower.is_empty()
                        || st.title.to_ascii_lowercase().contains(&query_lower)
                    {
                        hits.push(SearchHit::Store {
                            idx,
                            title: st.title.clone(),
                            subtitle: format!("{}  •  {}", st.source.label(), st.price_label),
                            cover_key: st.cover_key.clone(),
                            icon: st.source.icon_name(),
                        });
                    }
                    if hits.len() >= 4 {
                        break;
                    }
                }
            }
        }
        if (self.search_filter_idx == 0 || self.search_filter_idx == 4) && hits.len() < 4 {
            for (ci, cat) in SettingsCategory::ALL.into_iter().enumerate() {
                if query_lower.is_empty() || cat.label().to_ascii_lowercase().contains(&query_lower)
                {
                    hits.push(SearchHit::Setting {
                        cat,
                        cat_idx: ci,
                        title: cat.label(),
                        icon: cat.icon_name(),
                    });
                }
                if hits.len() >= 4 {
                    break;
                }
            }
        }

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .flex_col()
            .justify_between()
            // Top bar: ▲ ATRIUM TVOS + centered search pill
            .child(
                div()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .w(s.px(220.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .child(theme::atrium_triangle(s.px(24.0)))
                            .child(
                                div()
                                    .text_size(s.px(17.0))
                                    .font_weight(FontWeight::BOLD)
                                    .letter_spacing(s.px(1.2))
                                    .text_color(theme::text_primary())
                                    .child("ATRIUM TVOS"),
                            ),
                    )
                    .child(components::apply_focus_border(
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .w(s.px(560.0))
                            .h(s.px(48.0))
                            .px(s.px(18.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.focus.set("search:input");
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("search", s.px(19.0), false))
                            .child(
                                div()
                                    .text_size(s.px(18.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if self.search_query.is_empty() {
                                        theme::text_muted()
                                    } else {
                                        theme::text_primary()
                                    })
                                    .child(if self.search_query.is_empty() {
                                        "Search games, apps, media…|".to_string()
                                    } else {
                                        format!("{}|", self.search_query)
                                    }),
                            ),
                        self.focus.is_focused("search:input"),
                    ))
                    .child(div().w(s.px(220.0))),
            )
            // Center filters + fixed 4-column result track (NEVER stretches 1 result!)
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(24.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .children(filters.into_iter().enumerate().map(|(idx, lbl)| {
                                let active = self.search_filter_idx == idx;
                                div()
                                    .px(s.px(20.0))
                                    .py(s.px(8.0))
                                    .rounded(s.r_pill())
                                    .when(active, |d| {
                                        d.bg(theme::surface_cta_primary())
                                            .text_color(gpui::rgb(theme::CTA_TEXT_DARK))
                                    })
                                    .when(!active, |d| {
                                        d.bg(theme::surface_card(opaque))
                                            .border_1()
                                            .border_color(theme::border_chrome())
                                            .text_color(theme::text_primary())
                                    })
                                    .text_size(s.px(14.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.search_filter_idx = idx;
                                            cx.notify();
                                        }),
                                    )
                                    .child(lbl)
                            })),
                    )
                    .child(if hits.is_empty() {
                        components::empty_state_card(
                            "search",
                            "No Matching Results",
                            "Try a shorter query or clear the active filter pill.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children((0..4usize).map(|slot| {
                                let Some(hit) = hits.get(slot) else {
                                    // Invisible equal spacer keeps 1/2/3 results strictly 1/4 width!
                                    return div().flex_1().min_w_0().into_any_element();
                                };
                                match hit {
                                    SearchHit::Library {
                                        idx,
                                        title,
                                        subtitle,
                                        cover_key,
                                        icon,
                                    } => {
                                        let idx = *idx;
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .min_w_0()
                                            .p(s.px(14.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(12.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.close_overlay(cx);
                                                    v.open_installed_detail(idx, cx);
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(s.px(146.0))
                                                    .rounded(s.r_tag())
                                                    .overflow_hidden()
                                                    .child(components::async_cover_image(
                                                        cover_key.as_deref(),
                                                        icon,
                                                        s.r_tag(),
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(
                                                        s.title_card(div())
                                                            .truncate()
                                                            .child(title.clone()),
                                                    )
                                                    .child(
                                                        s.caption_meta(div())
                                                            .child(subtitle.clone()),
                                                    ),
                                            )
                                            .into_any_element()
                                    }
                                    SearchHit::Store {
                                        idx,
                                        title,
                                        subtitle,
                                        cover_key,
                                        icon,
                                    } => {
                                        let idx = *idx;
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .min_w_0()
                                            .p(s.px(14.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(12.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.close_overlay(cx);
                                                    v.open_store_detail(idx, cx);
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(s.px(146.0))
                                                    .rounded(s.r_tag())
                                                    .overflow_hidden()
                                                    .child(components::async_cover_image(
                                                        cover_key.as_deref(),
                                                        icon,
                                                        s.r_tag(),
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(
                                                        s.title_card(div())
                                                            .truncate()
                                                            .child(title.clone()),
                                                    )
                                                    .child(
                                                        s.caption_meta(div())
                                                            .child(subtitle.clone()),
                                                    ),
                                            )
                                            .into_any_element()
                                    }
                                    SearchHit::Setting {
                                        cat,
                                        cat_idx,
                                        title,
                                        icon,
                                    } => {
                                        let cat = *cat;
                                        let cat_idx = *cat_idx;
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .min_w_0()
                                            .p(s.px(14.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(12.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.close_overlay(cx);
                                                    v.router.navigate(
                                                        ShellRoute::Settings(cat),
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to(format!(
                                                        "settings:cat:{cat_idx}"
                                                    ));
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(s.px(146.0))
                                                    .rounded(s.r_tag())
                                                    .bg(theme::surface_inset())
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(theme::icon_svg(icon, s.px(48.0), true)),
                                            )
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(
                                                        s.title_card(div())
                                                            .truncate()
                                                            .child(*title),
                                                    )
                                                    .child(s.caption_meta(div()).child("Settings")),
                                            )
                                            .into_any_element()
                                    }
                                }
                            }))
                            .into_any_element()
                    }),
            )
            // Docked full-width bottom QWERTY OSK sheet
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .rounded_b_none()
                    .border_b_0()
                    .px(s.margin_x())
                    .pt(s.px(24.0))
                    .pb(s.px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(s.px(10.0))
                    .children(OSK_ROWS.iter().enumerate().map(|(r_idx, row)| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(s.px(10.0))
                            .children(row.iter().enumerate().map(|(c_idx, key)| {
                                let w = match *key {
                                    "Space" => 490.0,
                                    "Backspace" | "Shift" | "123" | "Search" => 112.0,
                                    _ => 68.0,
                                };
                                let fid = format!("search:osk:{r_idx}:{c_idx}");
                                let focused = self.focus.is_focused(&fid);
                                let key_owned = (*key).to_string();
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Inset, s, opaque)
                                        .w(s.px(w))
                                        .h(s.px(48.0))
                                        .bg(theme::surface_elevated(opaque))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.osk_row = r_idx;
                                                v.osk_col = c_idx;
                                                v.focus.set(format!("search:osk:{r_idx}:{c_idx}"));
                                                match key_owned.as_str() {
                                                    "Space" => v.search_query.push(' '),
                                                    "Backspace" => {
                                                        v.search_query.pop();
                                                    }
                                                    "Shift" | "123" => {}
                                                    "Search" => v.close_overlay(cx),
                                                    ch => v.search_query.push_str(ch),
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .text_size(s.px(if key.len() > 1 { 14.0 } else { 17.0 }))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(*key),
                                    focused,
                                )
                            }))
                    }))
                    .child(
                        div()
                            .w_full()
                            .pt(s.px(14.0))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().w(s.px(80.0)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(20.0))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::SwitchTabs, "Cursor"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Confirm, "Type"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Backspace, "Backspace"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Space, "Space"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Continue, "Search"),
                                        &self.input,
                                        s,
                                    )),
                            )
                            .child(
                                div()
                                    .w(s.px(80.0))
                                    .flex()
                                    .justify_end()
                                    .text_size(s.px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(self.telemetry.clock_label.clone()),
                            ),
                    ),
            )
    }
}
