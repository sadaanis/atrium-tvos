//! PS5-grade full-bleed Hero Home dashboard with dynamic backdrop switching & tile rail.

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::{SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb, rgba,
};

use super::catalog::{ConsoleTile, GAME_TILES, HomeSection, MEDIA_TILES};
use super::theme::{
    self, ACCENT_CYAN, BG_VOID, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WhenExt,
};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn active_home_tiles(&self) -> &'static [ConsoleTile] {
        match self.home_section {
            HomeSection::Games => GAME_TILES,
            HomeSection::Media => MEDIA_TILES,
        }
    }

    pub(crate) fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let route = self.router.current();
        let active_games = route == ShellRoute::Home && self.home_section == HomeSection::Games;
        let active_media = route == ShellRoute::Home && self.home_section == HomeSection::Media;
        let active_store = matches!(route, ShellRoute::Store(_));
        let active_settings = matches!(route, ShellRoute::Settings(_));

        let nav_item = |label: &'static str, active: bool, action: TopNavAction| {
            let color = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.apply_top_nav(action);
                        this.last_cue = Some(UiCue::FocusTick);
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .text_size(px(19.0))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(rgb(color))
                        .child(label),
                )
                .child(
                    div()
                        .w(px(if active { 24.0 } else { 0.0 }))
                        .h(px(3.0))
                        .rounded(px(999.0))
                        .bg(rgb(TEXT_PRIMARY)),
                )
        };

        let gpu_label = self
            .gpu_info
            .as_ref()
            .map(|g| format!("{:?}", g.vendor))
            .unwrap_or_else(|| "TVOS".to_string());

        div()
            .w_full()
            .h(px(76.0))
            .px(px(56.0))
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            // Left: Brand emblem + PS5-style section tabs
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(34.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay_open = false;
                                    this.home_section = HomeSection::Games;
                                    this.focused_tile = 0;
                                    this.router.navigate(ShellRoute::Home, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child(theme::atrium_logo(30.0))
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("ATRIUM"),
                            ),
                    )
                    .child(nav_item("Games", active_games, TopNavAction::Games))
                    .child(nav_item("Media", active_media, TopNavAction::Media))
                    .child(nav_item("Store", active_store, TopNavAction::Store))
                    .child(nav_item(
                        "Settings",
                        active_settings,
                        TopNavAction::Settings,
                    )),
            )
            // Right: subtle console status cluster
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.0))
                    .when(self.tvd_connected, |d| {
                        d.child(
                            div()
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(999.0))
                                .bg(theme::glass_fill(0xaa))
                                .border_1()
                                .border_color(theme::white_alpha(0x18))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(7.0))
                                .child(div().size(px(7.0)).rounded(px(999.0)).bg(rgb(STATUS_OK)))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .child(gpu_label),
                                ),
                        )
                    })
                    .child(
                        div()
                            .size(px(36.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.router.navigate(
                                        ShellRoute::Store(StoreTab::Apps),
                                        Instant::now(),
                                    );
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("search", 17.0, TEXT_PRIMARY)),
                    )
                    .child(
                        div()
                            .size(px(36.0))
                            .rounded(px(999.0))
                            .bg(if self.overlay_open {
                                rgba(0x38bdf840)
                            } else {
                                theme::white_alpha(0x12)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay_open = !this.overlay_open;
                                    this.last_cue = Some(UiCue::FocusTick);
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("sliders", 17.0, TEXT_PRIMARY)),
                    )
                    .child(
                        div()
                            .pl(px(5.0))
                            .pr(px(12.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x14))
                            .border_1()
                            .border_color(theme::white_alpha(0x18))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay_open = false;
                                    this.router.navigate(ShellRoute::Greeter, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .size(px(26.0))
                                    .rounded(px(999.0))
                                    .bg(rgb(ACCENT_CYAN))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(BG_VOID))
                                    .child(
                                        self.active_profile
                                            .chars()
                                            .next()
                                            .unwrap_or('L')
                                            .to_string(),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(self.active_profile.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(self.clock_label.clone()),
                    ),
            )
    }

    pub(crate) fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles = self.active_home_tiles();
        let active_idx = self.focused_tile.min(tiles.len().saturating_sub(1));
        let active = tiles[active_idx];

        let primary_route = active.route;
        let active_title = active.title;

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_VOID))
            // Full-bleed edge-to-edge hero photography
            .child(theme::cover_img(active.backdrop))
            // Multi-stop cinematic dark scrim
            .child(theme::hero_scrim())
            // Foreground console layout
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(self.render_top_bar(cx))
                    .child(
                        div()
                            .w_full()
                            .px(px(56.0))
                            .pb(px(30.0))
                            .flex()
                            .flex_col()
                            .gap(px(28.0))
                            // Hero copy & primary PlayStation-style white CTA
                            .child(
                                div()
                                    .max_w(px(680.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(14.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .w(px(3.0))
                                                    .h(px(14.0))
                                                    .rounded(px(999.0))
                                                    .bg(rgb(active.accent_hex)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_SECONDARY))
                                                    .child(active.eyebrow),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(52.0))
                                            .line_height(px(56.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(active.title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .line_height(px(25.0))
                                            .font_weight(FontWeight::NORMAL)
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(active.subtitle),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .children(
                                                active
                                                    .meta
                                                    .iter()
                                                    .enumerate()
                                                    .map(|(i, m)| theme::meta_badge(m, i == 0)),
                                            )
                                            .child(
                                                div()
                                                    .pl(px(8.0))
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(TEXT_MUTED))
                                                    .child(active.status_line),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .pt(px(6.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(14.0))
                                            .child(
                                                div()
                                                    .px(px(28.0))
                                                    .py(px(13.0))
                                                    .rounded(px(999.0))
                                                    .bg(rgb(TEXT_PRIMARY))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.last_cue =
                                                                Some(UiCue::ConfirmChime);
                                                            this.set_toast(format!(
                                                                "Opening {active_title}"
                                                            ));
                                                            this.router.navigate(
                                                                primary_route,
                                                                Instant::now(),
                                                            );
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(theme::icon_svg("play", 16.0, BG_VOID))
                                                    .child(
                                                        div()
                                                            .text_size(px(16.0))
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(BG_VOID))
                                                            .child(active.cta_label),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .px(px(22.0))
                                                    .py(px(13.0))
                                                    .rounded(px(999.0))
                                                    .bg(theme::white_alpha(0x1e))
                                                    .border_1()
                                                    .border_color(theme::white_alpha(0x28))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.overlay_open = true;
                                                            this.last_cue = Some(UiCue::FocusTick);
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(15.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(TEXT_PRIMARY))
                                                            .child(active.secondary_label),
                                                    ),
                                            ),
                                    ),
                            )
                            // PlayStation-style horizontal artwork tile rail
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.0))
                                    .children(tiles.iter().enumerate().map(|(idx, tile)| {
                                        let focused = idx == active_idx;
                                        let tile_route = tile.route;
                                        let card_h = if focused { 142.0 } else { 120.0 };
                                        let card_w = if focused { 252.0 } else { 206.0 };

                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    if this.focused_tile == idx {
                                                        this.last_cue = Some(UiCue::ConfirmChime);
                                                        this.router
                                                            .navigate(tile_route, Instant::now());
                                                    } else {
                                                        this.focused_tile = idx;
                                                        this.router
                                                            .focus_spring
                                                            .set_target(idx as f32, Instant::now());
                                                        this.last_cue = Some(UiCue::FocusTick);
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .w(px(card_w))
                                                    .h(px(card_h))
                                                    .rounded(px(16.0))
                                                    .overflow_hidden()
                                                    .bg(theme::glass_fill(0xcc))
                                                    .when(focused, |d| {
                                                        d.border_2().border_color(rgb(TEXT_PRIMARY))
                                                    })
                                                    .when(!focused, |d| {
                                                        d.border_1()
                                                            .border_color(theme::white_alpha(0x1f))
                                                            .opacity(0.78)
                                                    })
                                                    .child(theme::cover_img(tile.thumb))
                                                    .child(div().absolute().inset_0().bg(
                                                        gpui::linear_gradient(
                                                            0.0,
                                                            gpui::linear_color_stop(
                                                                theme::black_alpha(0xc8),
                                                                0.0,
                                                            ),
                                                            gpui::linear_color_stop(
                                                                theme::black_alpha(0x00),
                                                                0.55,
                                                            ),
                                                        ),
                                                    ))
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .bottom(px(10.0))
                                                            .left(px(12.0))
                                                            .right(px(12.0))
                                                            .text_size(px(if focused {
                                                                15.0
                                                            } else {
                                                                13.0
                                                            }))
                                                            .font_weight(if focused {
                                                                FontWeight::BOLD
                                                            } else {
                                                                FontWeight::MEDIUM
                                                            })
                                                            .text_color(rgb(TEXT_PRIMARY))
                                                            .child(tile.short_title),
                                                    ),
                                            )
                                    })),
                            )
                            // Clean bottom controller legend
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(18.0))
                                            .child(theme::glyph_hint("A / Enter", "Select"))
                                            .child(theme::glyph_hint("← →", "Browse"))
                                            .child(theme::glyph_hint("Tab", "Section"))
                                            .child(theme::glyph_hint("F12", "Quick Menu")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_MUTED))
                                            .child("Atrium TVOS 1.0  ·  Wayland 4-Plane"),
                                    ),
                            ),
                    ),
            )
    }

    fn apply_top_nav(&mut self, action: TopNavAction) {
        self.overlay_open = false;
        let now = Instant::now();
        match action {
            TopNavAction::Games => {
                self.home_section = HomeSection::Games;
                self.focused_tile = 0;
                self.router.navigate(ShellRoute::Home, now);
            }
            TopNavAction::Media => {
                self.home_section = HomeSection::Media;
                self.focused_tile = 0;
                self.router.navigate(ShellRoute::Home, now);
            }
            TopNavAction::Store => {
                self.router
                    .navigate(ShellRoute::Store(StoreTab::Games), now);
            }
            TopNavAction::Settings => {
                self.router.navigate(
                    ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
                    now,
                );
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum TopNavAction {
    Games,
    Media,
    Store,
    Settings,
}
