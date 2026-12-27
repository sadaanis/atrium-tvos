//! Screen 5 — Settings (Match Reference 5).
//!
//! Fixes:
//! - Strictly ONE `2px` solid `#FFFFFF` focus ring at a time (`apply_selected_surface` for
//!   selected-but-unfocused categories/sub-tabs/cards).
//! - 4 distinct live-bound `Display & Upscaling` sub-tabs (`Upscaler`, `Resolution`, `HDR`,
//!   `Half-Rate Shading`).
//! - Cleanly spaced Bonsai 2 model tier label (`"Ternary Bonsai 2 4B (PQ2_0 MTP)"`).
//! - Real PipeWire sink switching and volume controls (`launcher.rs`).

use std::time::Instant;

use atrium_ipc::GpuVendor;
use atrium_shell::launcher;
use atrium_shell::router::{
    AppearanceSubTab, CompatibilitySubTab, DisplaySubTab, DownloadsSettingsSubTab, OverlayMode,
    SettingsCategory, ShellRoute, StoreTab,
};
use atrium_shell::wallpaper::{ProceduralPreset, WallpaperBackendKind, detect_video_hwaccel_label};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, rgb,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

const SPATIAL_SCALERS: &[&str] = &["Off", "FSR 1", "NIS", "Integer"];

impl AtriumShellView {
    pub(crate) fn render_settings(
        &mut self,
        category: SettingsCategory,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            // Transparent backdrop lets the root WallpaperLayer visibly refract behind Liquid Glass!
            // Header
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .flex_none()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Home, Instant::now());
                                            v.focus.reset_to("home:hero");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("home", s.px(22.0), false)),
                            )
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(
                                                ShellRoute::Store(StoreTab::Catalogue),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("store:spotlight");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("store", s.px(22.0), false)),
                            )
                            .child(div().w(s.px(1.0)).h(s.px(22.0)).bg(theme::border_sheen()))
                            .child(s.title_page(div()).child("SETTINGS")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(16.0))
                                    .py(s.px(8.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.open_overlay(
                                                OverlayMode::GlobalSearch,
                                                "search:input",
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(components::action_badge(
                                        UiAction::Search,
                                        &self.input,
                                        s,
                                    ))
                                    .child(
                                        s.caption_meta(div())
                                            .text_color(theme::text_secondary())
                                            .child("Search Settings"),
                                    )
                                    .child(theme::icon_svg("search", s.px(16.0), false)),
                            )
                            .child(theme::icon_svg("settings", s.px(22.0), true)),
                    ),
            )
            // 2-Column Body
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
                    .flex()
                    .flex_row()
                    .gap(s.gutter_lg())
                    // Left Category Rail (~22%) — ONLY the single active FocusId gets the white border!
                    .child(
                        div()
                            .w(s.px(264.0))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .children(SettingsCategory::ALL.into_iter().enumerate().map(
                                |(idx, cat)| {
                                    let active = cat == category;
                                    let fid = format!("settings:cat:{idx}");
                                    let focused = self.focus.is_focused(&fid);
                                    let pointer_mode = self.input.is_pointer_mode();
                                    components::apply_focus_border(
                                        components::apply_pointer_hover(
                                            components::apply_selected_surface(
                                                components::glass_surface(
                                                    GlassVariant::Card,
                                                    s,
                                                    opaque,
                                                )
                                                .w_full()
                                                .h(s.px(54.0))
                                                .px(s.px(18.0))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(s.px(12.0))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.router.navigate(
                                                            ShellRoute::Settings(cat),
                                                            Instant::now(),
                                                        );
                                                        v.focus.reset_to(format!(
                                                            "settings:cat:{idx}"
                                                        ));
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(theme::icon_svg(
                                                    cat.icon_name(),
                                                    s.px(19.0),
                                                    active,
                                                ))
                                                .child(
                                                    div()
                                                        .text_size(s.px(15.0))
                                                        .font_weight(if active {
                                                            FontWeight::SEMIBOLD
                                                        } else {
                                                            FontWeight::MEDIUM
                                                        })
                                                        .text_color(if active {
                                                            theme::text_primary()
                                                        } else {
                                                            theme::text_secondary()
                                                        })
                                                        .child(cat.label()),
                                                ),
                                                active && !focused,
                                                opaque,
                                            ),
                                            pointer_mode && !focused,
                                            opaque,
                                        ),
                                        focused,
                                    )
                                },
                            )),
                    )
                    // Right Content Pane
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(s.px(18.0))
                            .child(match category {
                                SettingsCategory::DisplayAndUpscaling => self
                                    .render_settings_display(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::Appearance => self
                                    .render_settings_appearance(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::AudioAndTvControl => {
                                    self.render_settings_audio(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::Controllers => self
                                    .render_settings_controllers(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::Accounts => self
                                    .render_settings_accounts(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::MediaHub => {
                                    self.render_settings_media(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::AntiCheat => self
                                    .render_settings_anticheat(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::CouchAi => {
                                    self.render_settings_ai(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::Downloads => self
                                    .render_settings_downloads(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::Compatibility => self
                                    .render_settings_compatibility(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::System => self
                                    .render_settings_system(s, opaque, cx)
                                    .into_any_element(),
                            }),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Select"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                    ActionPrompt::new(UiAction::Options, "Reset"),
                    ActionPrompt::new(UiAction::Search, "Search"),
                ],
                &self.input,
                s,
                opaque,
            ))
            .when(self.theme_import_modal_open, |d| {
                d.child(self.render_theme_import_modal(s, opaque, cx))
            })
            .when(self.epic_auth_modal_open, |d| {
                d.child(self.render_epic_auth_modal(s, opaque, cx))
            })
            .when(self.steam_sync_modal_open, |d| {
                d.child(self.render_steam_sync_modal(s, opaque, cx))
            })
            .when(self.retro_auth_modal_open, |d| {
                d.child(self.render_retro_auth_modal(s, opaque, cx))
            })
    }

    fn render_settings_appearance(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            // [PrevTab] Themes | Wallpaper [NextTab]
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(10.0))
                    .child(components::action_badge(UiAction::PrevTab, &self.input, s))
                    .children(
                        AppearanceSubTab::ALL
                            .into_iter()
                            .enumerate()
                            .map(|(ti, tab)| {
                                let active = tab == self.appearance_sub_tab;
                                let fid = format!("settings:appearance_tab:{ti}");
                                let focused = self.focus.is_focused(&fid);
                                components::apply_focus_border(
                                    components::apply_selected_surface(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .px(s.px(20.0))
                                            .py(s.px(8.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.appearance_sub_tab = tab;
                                                    v.focus.set(format!(
                                                        "settings:appearance_tab:{ti}"
                                                    ));
                                                    cx.notify();
                                                }),
                                            )
                                            .text_size(s.px(14.0))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                theme::text_primary()
                                            } else {
                                                theme::text_secondary()
                                            })
                                            .child(tab.label()),
                                        active && !focused,
                                        opaque,
                                    ),
                                    focused,
                                )
                            }),
                    )
                    .child(components::action_badge(UiAction::NextTab, &self.input, s)),
            )
            .child(match self.appearance_sub_tab {
                AppearanceSubTab::Themes => self
                    .render_appearance_themes_tab(s, opaque, cx)
                    .into_any_element(),
                AppearanceSubTab::Wallpaper => self
                    .render_appearance_wallpaper_tab(s, opaque, cx)
                    .into_any_element(),
            })
    }

    fn render_appearance_themes_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_id = self.active_theme.id.clone();
        let themes_root_label = atrium_shell::theme_manager::themes_dir()
            .display()
            .to_string();
        let pointer_mode = self.input.is_pointer_mode();
        let cards_per_row = 3usize;
        let rows: Vec<Vec<_>> = self
            .discovered_themes
            .chunks(cards_per_row)
            .map(|c| c.to_vec())
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(s.px(16.0))
            .children(rows.into_iter().enumerate().map(|(ri, row)| {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(row.into_iter().enumerate().map(|(ci, th)| {
                        let idx = ri * cards_per_row + ci;
                        let is_active = th.id == active_id;
                        let fid = format!("settings:theme:{idx}");
                        let focused = self.focus.is_focused(&fid);
                        let th_id = th.id.clone();
                        let compiled = atrium_shell::theme_manager::compile_hydra_css(
                            &th.css_code,
                            self.router.policy.reduced_motion,
                        );
                        let meta_line = if th.is_builtin {
                            if compiled.has_animations {
                                format!("Built-in • {} rules • @keyframes", compiled.css_rule_count)
                            } else if compiled.css_rule_count > 0 {
                                format!("Built-in • {} rules", compiled.css_rule_count)
                            } else {
                                "Built-in • Default Liquid Glass".to_string()
                            }
                        } else if th.html_path.is_some() {
                            "Custom • HTML5 + CSS Bundle".to_string()
                        } else {
                            format!("Custom • {} rules", compiled.css_rule_count)
                        };
                        let has_sound = th.achievement_sound.is_some();
                        let swatch_bg = th.swatch_bg;
                        let swatch_card = th.swatch_card;
                        let swatch_accent = th.swatch_accent;
                        components::apply_focus_border(
                            components::apply_pointer_hover(
                                components::apply_selected_surface(
                                    components::glass_surface(GlassVariant::Card, s, opaque)
                                        .flex_1()
                                        .min_w_0()
                                        .h(s.px(196.0))
                                        .flex()
                                        .flex_col()
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.apply_theme_by_id(&th_id, cx);
                                                v.focus.set(format!("settings:theme:{idx}"));
                                            }),
                                        )
                                        // Live visual swatch preview strip
                                        .child(
                                            div()
                                                .w_full()
                                                .h(s.px(100.0))
                                                .bg(rgb(swatch_bg))
                                                .p(s.px(14.0))
                                                .flex()
                                                .flex_row()
                                                .items_end()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .w(gpui::relative(0.62))
                                                        .h(s.px(52.0))
                                                        .rounded(s.r_tag())
                                                        .bg(rgb(swatch_card))
                                                        .border_1()
                                                        .border_color(theme::border_sheen())
                                                        .p(s.px(10.0))
                                                        .flex()
                                                        .flex_col()
                                                        .justify_center()
                                                        .gap(s.px(5.0))
                                                        .child(
                                                            div()
                                                                .w(gpui::relative(0.65))
                                                                .h(s.px(5.0))
                                                                .rounded(s.r_pill())
                                                                .bg(rgb(swatch_accent)),
                                                        )
                                                        .child(
                                                            div()
                                                                .w(gpui::relative(0.42))
                                                                .h(s.px(4.0))
                                                                .rounded(s.r_pill())
                                                                .bg(theme::text_muted()),
                                                        ),
                                                )
                                                .when(has_sound, |d| {
                                                    d.child(components::badge_pill(
                                                        "Sound", true, s,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .p(s.px(14.0))
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(4.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(s.px(8.0))
                                                        .child(
                                                            s.title_card(div())
                                                                .truncate()
                                                                .child(th.name),
                                                        )
                                                        .when(is_active, |d| {
                                                            d.child(components::badge_pill(
                                                                "Active", true, s,
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    s.caption_meta(div())
                                                        .truncate()
                                                        .child(meta_line),
                                                ),
                                        ),
                                    is_active && !focused,
                                    opaque,
                                ),
                                pointer_mode && !focused,
                                opaque,
                            ),
                            focused,
                        )
                    }))
                    .children(
                        (0..cards_per_row.saturating_sub(0)).filter_map(|_| None::<gpui::Div>),
                    )
            }))
            .child(self.setting_action_row(
                "plus",
                "Import Hydra CSS Theme",
                format!("Scan folder: {themes_root_label}"),
                "Import",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.open_theme_import_modal(cx);
                },
            ))
            .child(self.setting_action_row(
                "refresh",
                "Reload Themes from Disk",
                "Rescans theme.css, index.html, custom fonts, and achievement sounds".to_string(),
                "Reload",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.reload_themes_async(cx);
                },
            ))
            .child(
                self.setting_action_row(
                    "volume",
                    "Test Achievement Unlock Sound",
                    self.active_theme
                        .achievement_sound
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| format!("Custom sound: {}", n.to_string_lossy()))
                        .unwrap_or_else(|| {
                            format!(
                                "Active theme: {} (built-in console unlock chime)",
                                self.active_theme.name
                            )
                        }),
                    "Play",
                    s,
                    opaque,
                    cx,
                    |v, cx| {
                        if !atrium_shell::theme_manager::play_achievement_sound(
                            v.active_theme.achievement_sound.as_deref(),
                        ) {
                            v.play_cue(atrium_shell::audio_haptics::UiCue::ConfirmChime);
                        }
                        v.set_toast("Played unlock sound preview");
                        cx.notify();
                    },
                ),
            )
    }

    fn render_appearance_wallpaper_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_backend = self.wallpaper.backend;
        let pointer_mode = self.input.is_pointer_mode();
        let guard_label = if self.wallpaper.is_suspended() {
            "Suspended • 0% GPU/CPU"
        } else {
            "Active • Behind Glass"
        };
        let guard_detail = if let Some(client) = &self.tvd_active_client {
            format!("Paused for fullscreen client: {client}")
        } else {
            self.wallpaper.last_status.clone()
        };

        div()
            .flex()
            .flex_col()
            .gap(s.px(16.0))
            // 5 Backend selector cards (3 + 2 clean rows)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .child(self.render_wallpaper_backend_card(
                        0,
                        WallpaperBackendKind::ALL[0],
                        active_backend == WallpaperBackendKind::ALL[0],
                        pointer_mode,
                        s,
                        opaque,
                        cx,
                    ))
                    .child(self.render_wallpaper_backend_card(
                        1,
                        WallpaperBackendKind::ALL[1],
                        active_backend == WallpaperBackendKind::ALL[1],
                        pointer_mode,
                        s,
                        opaque,
                        cx,
                    ))
                    .child(self.render_wallpaper_backend_card(
                        2,
                        WallpaperBackendKind::ALL[2],
                        active_backend == WallpaperBackendKind::ALL[2],
                        pointer_mode,
                        s,
                        opaque,
                        cx,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .child(self.render_wallpaper_backend_card(
                        3,
                        WallpaperBackendKind::ALL[3],
                        active_backend == WallpaperBackendKind::ALL[3],
                        pointer_mode,
                        s,
                        opaque,
                        cx,
                    ))
                    .child(self.render_wallpaper_backend_card(
                        4,
                        WallpaperBackendKind::ALL[4],
                        active_backend == WallpaperBackendKind::ALL[4],
                        pointer_mode,
                        s,
                        opaque,
                        cx,
                    )),
            )
            // Contextual backend options
            .when(
                active_backend == WallpaperBackendKind::ProceduralShader,
                |d| {
                    d.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(ProceduralPreset::ALL.into_iter().enumerate().map(
                                |(pi, preset)| {
                                    let selected = self.wallpaper.preset == preset;
                                    let fid = format!("settings:shader:{pi}");
                                    let focused = self.focus.is_focused(&fid);
                                    components::apply_focus_border(
                                        components::apply_pointer_hover(
                                            components::apply_selected_surface(
                                                components::glass_surface(
                                                    GlassVariant::Card,
                                                    s,
                                                    opaque,
                                                )
                                                .flex_1()
                                                .min_w_0()
                                                .p(s.px(16.0))
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(4.0))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.set_shader_preset(preset, cx);
                                                        v.focus
                                                            .set(format!("settings:shader:{pi}"));
                                                    }),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            s.title_card(div())
                                                                .child(preset.label()),
                                                        )
                                                        .when(selected, |dd| {
                                                            dd.child(components::badge_pill(
                                                                "Active", true, s,
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    s.caption_meta(div())
                                                        .child(preset.description()),
                                                ),
                                                selected && !focused,
                                                opaque,
                                            ),
                                            pointer_mode && !focused,
                                            opaque,
                                        ),
                                        focused,
                                    )
                                },
                            )),
                    )
                },
            )
            .when(active_backend == WallpaperBackendKind::LoopingVideo, |d| {
                d.child(self.setting_value_row(
                    "film",
                    "Hardware Video Decoder",
                    detect_video_hwaccel_label(),
                    s,
                    opaque,
                    cx,
                    |_, _| {},
                ))
            })
            // Mandatory 0% In-Game Overhead Guard telemetry card
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.micro_label(div()).child("IN-GAME OVERHEAD GUARD"))
                            .child(s.body(div()).child(guard_detail)),
                    )
                    .child(components::badge_pill(guard_label, true, s)),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_wallpaper_backend_card(
        &self,
        idx: usize,
        kind: WallpaperBackendKind,
        selected: bool,
        pointer_mode: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let fid = format!("settings:wp:{idx}");
        let focused = self.focus.is_focused(&fid);
        components::apply_focus_border(
            components::apply_pointer_hover(
                components::apply_selected_surface(
                    components::glass_surface(GlassVariant::Card, s, opaque)
                        .flex_1()
                        .min_w_0()
                        .h(s.px(112.0))
                        .p(s.px(16.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.set_wallpaper_backend(kind, cx);
                                v.focus.set(format!("settings:wp:{idx}"));
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(theme::icon_svg(kind.icon_name(), s.px(20.0), selected))
                                .when(selected, |d| {
                                    d.child(components::badge_pill("Active", true, s))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(s.px(2.0))
                                .child(s.title_card(div()).truncate().child(kind.label()))
                                .child(s.caption_meta(div()).truncate().child(kind.description())),
                        ),
                    selected && !focused,
                    opaque,
                ),
                pointer_mode && !focused,
                opaque,
            ),
            focused,
        )
    }

    fn render_theme_import_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let preview = if self.theme_import_input.is_empty() {
            "/path/to/theme-folder or https://.../theme.css|".to_string()
        } else {
            format!("{}|", self.theme_import_input)
        };
        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.margin_x())
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(660.0))
                    .p(s.px(32.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(18.0))
                    .child(s.title_page(div()).child("Import Hydra CSS Theme"))
                    .child(s.body(div()).child(
                        "Type a local folder path containing theme.css / index.html, or an HTTPS URL to a CSS file.",
                    ))
                    .child(components::apply_focus_border(
                        components::glass_surface(GlassVariant::Inset, s, opaque)
                            .w_full()
                            .h(s.px(50.0))
                            .px(s.px(16.0))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .text_size(s.px(15.0))
                                    .text_color(if self.theme_import_input.is_empty() {
                                        theme::text_muted()
                                    } else {
                                        theme::text_primary()
                                    })
                                    .truncate()
                                    .child(preview),
                            ),
                        self.focus.is_focused("modal:theme_import:input"),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(s.px(12.0))
                            .child(
                                components::glass_pill_button(
                                    "Cancel",
                                    None,
                                    self.focus.is_focused("modal:theme_import:cancel"),
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_theme_import_modal(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Import Theme",
                                    Some("download"),
                                    self.focus.is_focused("modal:theme_import:submit"),
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.submit_theme_import(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_settings_display(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            // [LB] sub-tabs [RB] — selected uses subtle elevated fill, NEVER duplicate white border
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(10.0))
                    .child(components::action_badge(UiAction::PrevTab, &self.input, s))
                    .children(DisplaySubTab::ALL.into_iter().enumerate().map(|(ti, tab)| {
                        let active = tab == self.display_sub_tab;
                        let fid = format!("settings:subtab:{ti}");
                        let focused = self.focus.is_focused(&fid);
                        components::apply_focus_border(
                            components::apply_selected_surface(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(20.0))
                                    .py(s.px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.display_sub_tab = tab;
                                            v.focus.set(format!("settings:subtab:{ti}"));
                                            cx.notify();
                                        }),
                                    )
                                    .text_size(s.px(14.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if active {
                                        theme::text_primary()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .child(tab.label()),
                                active && !focused,
                                opaque,
                            ),
                            focused,
                        )
                    }))
                    .child(components::action_badge(UiAction::NextTab, &self.input, s)),
            )
            // Distinct live-bound content panel per sub-tab
            .child(match self.display_sub_tab {
                DisplaySubTab::Upscaler => self
                    .render_display_upscaler_tab(s, opaque, cx)
                    .into_any_element(),
                DisplaySubTab::Resolution => self
                    .render_display_resolution_tab(s, opaque, cx)
                    .into_any_element(),
                DisplaySubTab::Hdr => self
                    .render_display_hdr_tab(s, opaque, cx)
                    .into_any_element(),
                DisplaySubTab::HalfRateShading => self
                    .render_display_vrs_tab(s, opaque, cx)
                    .into_any_element(),
            })
    }

    fn render_display_upscaler_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vendor = self
            .gpu_info
            .as_ref()
            .map(|g| g.vendor)
            .unwrap_or(GpuVendor::Unknown);
        let gpu_label = self
            .gpu_info
            .as_ref()
            .map(|g| format!("{:?} {} ({})", g.vendor, g.arch, g.driver_in_use))
            .unwrap_or_else(|| "Auto-Detected GPU".to_string());

        let mut cards: Vec<(&str, &str, &str)> = vec![
            (
                "Auto",
                "Dynamically balances image quality and performance based on GPU load.",
                "diagrams/wireframe-auto.svg",
            ),
            (
                "FSR 4",
                "Temporal upscaling with crisp motion stability and edge recovery.",
                "diagrams/wireframe-fsr4.svg",
            ),
        ];
        if vendor == GpuVendor::Nvidia {
            cards.push((
                "DLSS",
                "Hardware-accelerated super resolution using NVIDIA Tensor cores.",
                "diagrams/wireframe-xess.svg",
            ));
        } else {
            cards.push((
                "XeSS",
                "Hardware-accelerated super sampling with sharp fine detail.",
                "diagrams/wireframe-xess.svg",
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap(s.px(16.0))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(cards.into_iter().enumerate().map(
                        |(idx, (title, desc, diagram))| {
                            let selected = self.upscaler_idx == idx;
                            let fid = format!("settings:upscaler:{idx}");
                            let focused = self.focus.is_focused(&fid);
                            components::apply_focus_border(
                                components::apply_selected_surface(
                                    components::glass_surface(GlassVariant::Card, s, opaque)
                                        .flex_1()
                                        .min_w_0()
                                        .h(s.px(244.0))
                                        .overflow_hidden()
                                        .flex()
                                        .flex_col()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.upscaler_idx = idx;
                                                v.focus.set(format!("settings:upscaler:{idx}"));
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(s.px(140.0))
                                                .overflow_hidden()
                                                .bg(theme::surface_inset())
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(theme::diagram_svg(
                                                    diagram,
                                                    s.px(190.0),
                                                    s.px(108.0),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .p(s.px(16.0))
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(6.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(s.title_card(div()).child(title))
                                                        .when(selected, |d| {
                                                            d.child(components::badge_pill(
                                                                "Active", true, s,
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(s.px(13.0))
                                                        .line_height(s.px(18.0))
                                                        .text_color(theme::text_secondary())
                                                        .child(desc),
                                                ),
                                        ),
                                    selected && !focused,
                                    opaque,
                                ),
                                focused,
                            )
                        },
                    )),
            )
            .child(self.setting_toggle_row(
                "shield",
                "Anti-Cheat Safe Mode",
                Some(&format!("Detected GPU: {gpu_label}")),
                self.anticheat_safe_mode,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.anticheat_safe_mode = !v.anticheat_safe_mode;
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "motion",
                "Reduced Motion",
                Some("Replaces spatial slides with fast crossfades"),
                self.router.policy.reduced_motion,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.policy.reduced_motion = !v.router.policy.reduced_motion;
                    v.wizard.flags.reduced_motion = v.router.policy.reduced_motion;
                    cx.notify();
                },
            ))
    }

    fn render_display_resolution_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode_label = self
            .telemetry
            .display_modes
            .get(self.display_mode_idx)
            .or_else(|| self.telemetry.display_modes.first())
            .map(|m| m.label.clone())
            .unwrap_or_else(|| "Native (Auto)".to_string());
        let mode_count = self.telemetry.display_modes.len();

        let fps_labels = ["60 Hz", "90 Hz", "120 Hz", "144 Hz"];
        let refresh = fps_labels[self.fps_cap_idx.min(fps_labels.len() - 1)];
        let scale_frac = ((self.ui_scale_pct as f32 - 80.0) / 60.0).clamp(0.0, 1.0);

        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(self.setting_value_row(
                "monitor",
                "Output Resolution & Refresh",
                &mode_label,
                s,
                opaque,
                cx,
                move |v, cx| {
                    if !v.telemetry.display_modes.is_empty() {
                        v.display_mode_idx =
                            (v.display_mode_idx + 1) % v.telemetry.display_modes.len();
                        let next_lbl = v.telemetry.display_modes[v.display_mode_idx].label.clone();
                        v.set_toast(format!("Selected output mode {next_lbl}"));
                    }
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "refresh",
                "Target Frame Rate Cap",
                refresh,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.fps_cap_idx = (v.fps_cap_idx + 1) % 4;
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "refresh",
                "Variable Refresh Rate (VRR / Adaptive Sync)",
                Some(&format!(
                    "Detected {mode_count} compositor/DRM display mode(s)"
                )),
                self.vrr_enabled,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.vrr_enabled = !v.vrr_enabled;
                    cx.notify();
                },
            ))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(22.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.ui_scale_pct = if v.ui_scale_pct >= 130 {
                                85
                            } else {
                                v.ui_scale_pct + 15
                            };
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child("UI Scale"),
                            )
                            .child(
                                s.caption_meta(div())
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(format!("{}%", self.ui_scale_pct)),
                            ),
                    )
                    .child(components::monochrome_slider_h(scale_frac, 600.0, s)),
            )
    }

    fn render_display_hdr_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let peak_frac = ((self.hdr_peak_nits as f32 - 300.0) / 1700.0).clamp(0.0, 1.0);
        let sdr_frac = ((self.sdr_brightness_nits as f32 - 80.0) / 320.0).clamp(0.0, 1.0);
        let hdr_status = if self.hdr_enabled {
            "Active (HDR10 PQ / BT.2020)"
        } else {
            "SDR Fallback (BT.709)"
        };

        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(self.setting_toggle_row(
                "monitor",
                "HDR10 Output",
                Some(hdr_status),
                self.hdr_enabled,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.hdr_enabled = !v.hdr_enabled;
                    cx.notify();
                },
            ))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(22.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.hdr_peak_nits = match v.hdr_peak_nits {
                                0..=499 => 600,
                                500..=799 => 1000,
                                800..=1199 => 1400,
                                _ => 400,
                            };
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child("HDR Peak Brightness"),
                            )
                            .child(
                                s.caption_meta(div())
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(format!("{} nits", self.hdr_peak_nits)),
                            ),
                    )
                    .child(components::monochrome_slider_h(peak_frac, 600.0, s)),
            )
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(22.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.sdr_brightness_nits = match v.sdr_brightness_nits {
                                0..=150 => 200,
                                151..=250 => 280,
                                _ => 120,
                            };
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child("SDR Content Brightness"),
                            )
                            .child(
                                s.caption_meta(div())
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(format!("{} nits", self.sdr_brightness_nits)),
                            ),
                    )
                    .child(components::monochrome_slider_h(sdr_frac, 600.0, s)),
            )
    }

    fn render_display_vrs_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let radv_capable = self
            .gpu_info
            .as_ref()
            .is_some_and(|g| g.vendor == GpuVendor::Amd || g.supports_vrs_2x2);
        let vrs_note = if radv_capable {
            "RADV force_vrs 2x2 reduces fragment shading load on handheld AMD GPUs."
        } else {
            "Unavailable on Intel/NVIDIA GPUs — Gamescope spatial scaling fallback stays active."
        };
        let scaler = SPATIAL_SCALERS[self.spatial_scaler_idx % SPATIAL_SCALERS.len()];

        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(self.setting_toggle_row(
                "cpu",
                "Half-Rate Shading (RADV VRS 2×2)",
                Some(vrs_note),
                radv_capable && self.vrs_enabled,
                s,
                opaque,
                cx,
                move |v, cx| {
                    if radv_capable {
                        v.vrs_enabled = !v.vrs_enabled;
                    } else {
                        v.set_toast("RADV VRS requires an AMD GPU");
                    }
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "sliders",
                "Gamescope Spatial Scaling Fallback",
                scaler,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.spatial_scaler_idx = (v.spatial_scaler_idx + 1) % SPATIAL_SCALERS.len();
                    cx.notify();
                },
            ))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(6.0))
                    .child(s.micro_label(div()).child("DRIVER COMPATIBILITY"))
                    .child(s.body(div()).child(if radv_capable {
                        "AMD RADV detected: VRS 2×2 and FSR 4 / FSR 1 pipelines are available."
                    } else {
                        "Non-AMD graphics detected: half-rate shading is automatically bypassed to prevent visual corruption."
                    })),
            )
    }

    fn render_settings_audio(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sink_label = self
            .telemetry
            .audio_sinks
            .get(self.audio_output_idx)
            .or_else(|| self.telemetry.audio_sinks.first())
            .map(|k| k.label.clone())
            .unwrap_or_else(|| "System Default".to_string());

        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Audio & TV Control"))
            .child(self.setting_value_row(
                "volume",
                "Master Output Volume",
                &format!("{}%", self.volume_pct),
                s,
                opaque,
                cx,
                |v, cx| {
                    v.volume_pct = (v.volume_pct + 10) % 110;
                    launcher::set_system_volume(v.volume_pct);
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "volume",
                "UI Sound Effects",
                Some("Subtle tactile focus, confirm, and back cues"),
                self.ui_sounds_enabled,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.ui_sounds_enabled = !v.ui_sounds_enabled;
                    if v.ui_sounds_enabled {
                        v.play_cue(atrium_shell::audio_haptics::UiCue::FocusTick);
                    }
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "headphones",
                "Active Audio Output",
                &sink_label,
                s,
                opaque,
                cx,
                |v, cx| {
                    if !v.telemetry.audio_sinks.is_empty() {
                        v.audio_output_idx =
                            (v.audio_output_idx + 1) % v.telemetry.audio_sinks.len();
                        let sink = v.telemetry.audio_sinks[v.audio_output_idx].clone();
                        launcher::set_default_audio_sink(&sink.id);
                        v.set_toast(format!("Audio output: {}", sink.label));
                    }
                    cx.notify();
                },
            ))
            .child(
                self.setting_action_row(
                    "bridge",
                    "Atrium Bridge (ESP32)",
                    self.telemetry
                        .esp32_device
                        .as_ref()
                        .map(|d| format!("Detected: {}", d.board_label))
                        .unwrap_or_else(|| {
                            "Plug in an ESP32 over USB-C to flash firmware".to_string()
                        }),
                    "Open Flasher",
                    s,
                    opaque,
                    cx,
                    |v, cx| {
                        v.open_overlay(OverlayMode::BridgeModal, "bridge:flash", cx);
                    },
                ),
            )
    }

    fn render_settings_controllers(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let controller_name = self
            .telemetry
            .primary_controller_name
            .clone()
            .unwrap_or_else(|| "No Controller Connected".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Controllers & Input Mapping"))
            .child(self.setting_action_row(
                "gamepad",
                &controller_name,
                format!("Connected devices: {}", self.telemetry.controller_count),
                "Edit Mapping",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.sidebar_nav_idx = 2;
                    v.open_overlay(OverlayMode::ExpandedSidebar, "sidebar:nav:2", cx);
                },
            ))
            .child(self.setting_value_row(
                "sliders",
                "Active Mapping Profile",
                self.active_input_profile,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.active_input_profile = match v.active_input_profile {
                        "Standard Console" => "Dual-Stick Shooter",
                        "Dual-Stick Shooter" => "Media Remote",
                        _ => "Standard Console",
                    };
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "gamepad",
                "Active Prompt Glyph Family",
                self.input.active_device.label(),
                s,
                opaque,
                cx,
                |v, cx| {
                    use atrium_shell::input::ActiveInputDevice;
                    let next = match v.input.active_device {
                        ActiveInputDevice::KeyboardMouse => ActiveInputDevice::PlayStation,
                        ActiveInputDevice::PlayStation => ActiveInputDevice::Xbox,
                        ActiveInputDevice::Xbox => ActiveInputDevice::Nintendo,
                        ActiveInputDevice::Nintendo => ActiveInputDevice::KeyboardMouse,
                    };
                    v.input.set_device(next);
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "refresh",
                "Nintendo Confirm / Cancel Swap",
                Some("When ON, bottom face button confirms and right button goes back"),
                self.input.nintendo_swap_confirm,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.input.nintendo_swap_confirm = !v.input.nintendo_swap_confirm;
                    cx.notify();
                },
            ))
    }

    fn render_settings_accounts(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let steam_count = self
            .library_items
            .iter()
            .filter(|i| i.source == atrium_shell::library_scanner::SourceKind::Steam)
            .count();
        let epic_sub = if self.epic_status.authenticated {
            format!(
                "Signed in as {}  •  Isolated Legendary profile",
                self.epic_status
                    .display_name
                    .as_deref()
                    .unwrap_or("Epic User")
            )
        } else if self.epic_status.legendary_installed {
            "Not signed in  •  Native Legendary ready".to_string()
        } else {
            "Not signed in  •  Click Sign In to connect Epic via Legendary".to_string()
        };
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                s.title_card(div())
                    .child("Console Profiles & Store Accounts"),
            )
            .child(self.setting_action_row(
                "user",
                "Active Console Profile",
                self.active_profile.clone(),
                "Switch Profile",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::Greeter, Instant::now());
                    v.focus.reset_to("greeter:profile:0");
                    cx.notify();
                },
            ))
            .child(self.setting_action_row(
                "steam",
                "Steam Account",
                format!("{steam_count} title(s) discovered locally"),
                "Sync Owned Games",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.open_steam_sync_modal(cx);
                },
            ))
            .child(self.setting_action_row(
                "epic",
                "Epic Games Account (Native Legendary)",
                epic_sub,
                if self.epic_status.authenticated {
                    "Sync Library"
                } else {
                    "Sign In"
                },
                s,
                opaque,
                cx,
                |v, cx| {
                    if v.epic_status.authenticated {
                        v.sync_epic_library(cx);
                    } else {
                        v.open_epic_auth_modal(cx);
                    }
                },
            ))
            .when(self.epic_status.authenticated, |d| {
                d.child(self.setting_action_row(
                    "epic",
                    "Epic Session",
                    self.epic_status.config_dir.clone(),
                    "Sign Out",
                    s,
                    opaque,
                    cx,
                    |v, cx| v.sign_out_epic(cx),
                ))
            })
            .child(self.setting_action_row(
                "star",
                "RetroAchievements",
                if self.retro_config.configured {
                    format!(
                        "Linked as {} ({})",
                        self.retro_config.username, self.retro_config.masked_key
                    )
                } else {
                    "Not linked — Connect for Classics achievements".to_string()
                },
                if self.retro_config.configured {
                    "Manage"
                } else {
                    "Configure"
                },
                s,
                opaque,
                cx,
                |v, cx| {
                    v.open_retro_auth_modal(cx);
                },
            ))
    }

    fn render_retro_auth_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let user_disp = if self.retro_user_input.is_empty() {
            "RetroAchievements Username".to_string()
        } else if self.retro_user_focused {
            format!("{}|", self.retro_user_input)
        } else {
            self.retro_user_input.clone()
        };
        let key_disp = if self.retro_key_input.is_empty() {
            "Web API Key (stored with 0600 permissions)".to_string()
        } else if self.retro_key_focused {
            format!("{}|", "•".repeat(self.retro_key_input.len().min(32)))
        } else {
            "•".repeat(self.retro_key_input.len().min(32))
        };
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
                    .w(s.px(660.0))
                    .max_w(gpui::relative(0.92))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_page(div()).child("RetroAchievements Account"))
                            .child(s.caption_meta(div()).child(
                                "Connect your RetroAchievements Web API key to sync Classic console progress into Trophies.",
                            )),
                    )
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .w_full()
                                .h(s.px(40.0))
                                .px(s.px(16.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.retro_user_focused = true;
                                        v.retro_key_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(if self.retro_user_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(user_disp),
                                ),
                            self.retro_user_focused,
                        ),
                    )
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .w_full()
                                .h(s.px(40.0))
                                .px(s.px(16.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.retro_key_focused = true;
                                        v.retro_user_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(if self.retro_key_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(key_disp),
                                ),
                            self.retro_key_focused,
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(s.px(10.0))
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_retro_auth_modal(cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Save & Sync",
                                    Some("check-circle"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.submit_retro_config_async(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_settings_compatibility(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(10.0))
                    .child(components::action_badge(UiAction::PrevTab, &self.input, s))
                    .children(
                        CompatibilitySubTab::ALL
                            .into_iter()
                            .enumerate()
                            .map(|(ti, tab)| {
                                let active = tab == self.compat_sub_tab;
                                let fid = format!("settings:compat_tab:{ti}");
                                let focused = self.focus.is_focused(&fid);
                                components::apply_focus_border(
                                    components::apply_selected_surface(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .px(s.px(20.0))
                                            .py(s.px(8.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.compat_sub_tab = tab;
                                                    v.focus
                                                        .set(format!("settings:compat_tab:{ti}"));
                                                    cx.notify();
                                                }),
                                            )
                                            .text_size(s.px(14.0))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                theme::text_primary()
                                            } else {
                                                theme::text_secondary()
                                            })
                                            .child(tab.label()),
                                        active && !focused,
                                        opaque,
                                    ),
                                    focused,
                                )
                            }),
                    )
                    .child(components::action_badge(UiAction::NextTab, &self.input, s)),
            )
            .child(match self.compat_sub_tab {
                CompatibilitySubTab::ProtonVersions => self
                    .render_compat_proton_tab(s, opaque, cx)
                    .into_any_element(),
                CompatibilitySubTab::EpicAndUmu => self
                    .render_compat_tools_tab(s, opaque, cx)
                    .into_any_element(),
            })
    }

    fn render_compat_proton_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("compat-proton-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(s.micro_label(div()).child(format!(
                        "INSTALLED PROTON VERSIONS  •  {}",
                        self.installed_protons.len()
                    )))
                    .child(
                        components::glass_pill_button(
                            if self.proton_releases_loading {
                                "Fetching…"
                            } else {
                                "Check Releases"
                            },
                            Some("refresh"),
                            false,
                            s,
                            opaque,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.fetch_proton_releases_async(cx);
                            }),
                        ),
                    ),
            )
            .children(self.installed_protons.iter().map(|p| {
                let set_name = p.name.clone();
                let rm_name = p.name.clone();
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .flex_none()
                    .px(s.px(20.0))
                    .py(s.px(14.0))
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
                            .flex_col()
                            .gap(s.px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(s.title_card(div()).truncate().child(p.name.clone()))
                                    .when(p.is_default, |d| {
                                        d.child(components::badge_pill("Default", true, s))
                                    }),
                            )
                            .child(s.caption_meta(div()).truncate().child(p.path.clone())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .gap(s.px(8.0))
                            .when(!p.is_default, |d| {
                                d.child(
                                    components::glass_pill_button(
                                        "Set Default",
                                        None,
                                        false,
                                        s,
                                        opaque,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.set_default_proton_version(set_name.clone(), cx);
                                        }),
                                    ),
                                )
                            })
                            .when(p.removable, |d| {
                                d.child(
                                    components::glass_pill_button("Remove", None, false, s, opaque)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.remove_proton_version_by_name(
                                                    rm_name.clone(),
                                                    cx,
                                                );
                                            }),
                                        ),
                                )
                            }),
                    )
            }))
            .child(
                s.micro_label(div())
                    .flex_none()
                    .pt(s.px(6.0))
                    .child("AVAILABLE ON GITHUB (GE-PROTON & PROTON-CACHYOS)"),
            )
            .child(if self.proton_releases.is_empty() {
                components::empty_state_card(
                    "cpu",
                    if self.proton_releases_loading {
                        "Checking GitHub Releases…"
                    } else {
                        "Click Check Releases to Browse"
                    },
                    "Downloads verify .sha512sum checksums before extracting to compatibilitytools.d.",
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
                    .gap(s.px(10.0))
                    .pb(s.px(16.0))
                    .children(self.proton_releases.iter().map(|rel| {
                        let tag = rel.tag.clone();
                        let dl_url = rel.download_url.clone();
                        let sha_url = rel.sha512_url.clone().unwrap_or_default();
                        let mb = rel.size_bytes / (1024 * 1024);
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .w_full()
                            .flex_none()
                            .px(s.px(20.0))
                            .py(s.px(14.0))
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
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .child(
                                                s.title_card(div())
                                                    .truncate()
                                                    .child(rel.tag.clone()),
                                            )
                                            .child(components::badge_pill(&rel.family, false, s))
                                            .when(rel.sha512_url.is_some(), |d| {
                                                d.child(components::badge_pill(
                                                    "SHA-512 Verified",
                                                    true,
                                                    s,
                                                ))
                                            }),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .child(format!(
                                                "{}  •  {} MB",
                                                rel.published_date, mb
                                            )),
                                    ),
                            )
                            .child(if rel.installed {
                                components::badge_pill("Installed", true, s).into_any_element()
                            } else {
                                components::primary_pill_button(
                                    "Install",
                                    Some("download"),
                                    false,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.install_proton_release_async(
                                            tag.clone(),
                                            dl_url.clone(),
                                            sha_url.clone(),
                                            cx,
                                        );
                                    }),
                                )
                                .into_any_element()
                            })
                    }))
                    .into_any_element()
            })
    }

    fn render_compat_tools_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.compat_tools;
        let rows = [
            (
                "legendary",
                "Legendary CLI (Native Epic)",
                t.legendary,
                "Isolated per-user Epic Games download & launch backend",
            ),
            (
                "umu-run",
                "UMU Compatibility Runner",
                t.umu_run,
                "Unified Windows game runtime with automatic protonfixes",
            ),
            (
                "winetricks",
                "Winetricks",
                t.winetricks,
                "Per-prefix runtime DLL installer (vcrun2022, d3dcompiler)",
            ),
            (
                "gamemoderun",
                "GameMode",
                t.gamemoderun,
                "Automatic CPU governor & I/O priority boost during gameplay",
            ),
            (
                "mangohud",
                "MangoHud",
                t.mangohud,
                "Optional per-game frame-time & telemetry overlay",
            ),
            (
                "gamescope",
                "Gamescope",
                t.gamescope,
                "Nested micro-compositor for resolution, refresh & HDR control",
            ),
        ];
        div()
            .flex()
            .flex_col()
            .gap(s.px(12.0))
            .children(rows.chunks(2).map(|pair| {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(pair.iter().map(|(_, label, present, desc)| {
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .p(s.px(18.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(s.title_card(div()).truncate().child(*label))
                                    .child(components::badge_pill(
                                        if *present { "Installed" } else { "Missing" },
                                        *present,
                                        s,
                                    )),
                            )
                            .child(s.caption_meta(div()).child(*desc))
                    }))
            }))
            .when(!t.legendary, |d| {
                d.child(self.setting_action_row(
                    "download",
                    "Install Legendary CLI (Isolated venv)",
                    "Installs legendary-gl into ~/.local/share/atrium/legendary/venv".to_string(),
                    "Install Legendary",
                    s,
                    opaque,
                    cx,
                    |v, cx| v.install_legendary_async(cx),
                ))
            })
            .child(self.setting_action_row(
                "epic",
                "Epic Games Profile Path",
                if self.epic_status.config_dir.is_empty() {
                    "~/.config/atrium/legendary".to_string()
                } else {
                    self.epic_status.config_dir.clone()
                },
                "Manage Account",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.open_epic_auth_modal(cx);
                },
            ))
    }

    fn render_epic_auth_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let code_disp = if self.epic_auth_code_input.is_empty() {
            "Paste authorizationCode or full JSON from Epic redirect…".to_string()
        } else if self.epic_auth_code_focused {
            format!("{}|", self.epic_auth_code_input)
        } else {
            self.epic_auth_code_input.clone()
        };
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
                    .w(s.px(700.0))
                    .max_w(gpui::relative(0.92))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_page(div()).child("Sign In to Epic Games"))
                            .child(s.caption_meta(div()).child(
                                "Uses isolated Legendary config under ~/.config/atrium/legendary (no Heroic required).",
                            )),
                    )
                    .when(!self.epic_status.legendary_installed, |d| {
                        d.child(self.setting_action_row(
                            "download",
                            "Legendary CLI Required",
                            "Install legendary-gl into an isolated user venv first".to_string(),
                            "Install Legendary",
                            s,
                            opaque,
                            cx,
                            |v, cx| v.install_legendary_async(cx),
                        ))
                    })
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .w_full()
                                .h(s.px(42.0))
                                .px(s.px(16.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.epic_auth_code_focused = true;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(if self.epic_auth_code_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(code_disp),
                                ),
                            self.epic_auth_code_focused,
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(s.px(10.0))
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_epic_auth_modal(cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Open Epic Login",
                                    Some("link"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.open_epic_login_browser(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Sign In with Code",
                                    Some("check-circle"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.submit_epic_auth_code(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_steam_sync_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sid_disp = if self.steam_sync_id_input.is_empty() {
            "64-bit SteamID (e.g. 76561198...)".to_string()
        } else if self.steam_sync_id_focused {
            format!("{}|", self.steam_sync_id_input)
        } else {
            self.steam_sync_id_input.clone()
        };
        let key_disp = if self.steam_sync_key_input.is_empty() {
            "Steam Web API key (stored 0600 locally)".to_string()
        } else if self.steam_sync_key_focused {
            format!("{}|", "•".repeat(self.steam_sync_key_input.len().min(32)))
        } else {
            "•".repeat(self.steam_sync_key_input.len().min(32))
        };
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
                    .w(s.px(660.0))
                    .max_w(gpui::relative(0.92))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_page(div()).child("Sync Owned Steam Games"))
                            .child(s.caption_meta(div()).child(
                                "Merges owned Steam titles with local appmanifest_*.acf libraries into atrium.db.",
                            )),
                    )
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .w_full()
                                .h(s.px(40.0))
                                .px(s.px(16.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.steam_sync_id_focused = true;
                                        v.steam_sync_key_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(div().truncate().text_size(s.px(13.0)).child(sid_disp)),
                            self.steam_sync_id_focused,
                        ),
                    )
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .w_full()
                                .h(s.px(40.0))
                                .px(s.px(16.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.steam_sync_key_focused = true;
                                        v.steam_sync_id_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(div().truncate().text_size(s.px(13.0)).child(key_disp)),
                            self.steam_sync_key_focused,
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(s.px(10.0))
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_steam_sync_modal(cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Save & Sync",
                                    Some("refresh"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.submit_steam_sync(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_settings_media(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ha_sub = if self.holyarrs_status.reachable {
            "Online at 127.0.0.1:6262 • auto-throttles during gameplay".to_string()
        } else if self.holyarrs_status.autostart_enabled {
            "Registered for boot auto-start (127.0.0.1:6262 • 128M cap)".to_string()
        } else {
            "Lightweight background AIO *arr daemon (127.0.0.1:6262 • Nice 10)".to_string()
        };
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Moonfin × HolyArrs Media Hub"))
            .child(self.setting_toggle_row(
                "moonfin",
                "Moonfin Media Hub",
                Some("Built-in 10-foot frontend fused with HolyArrs & legal Live TV"),
                self.wizard.flags.aio_media_hub,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("aio_media_hub", cx),
            ))
            .child(self.setting_action_row(
                "automation",
                "HolyArrs AIO *arr Backend",
                ha_sub,
                if self.holyarrs_status.reachable {
                    "Open Hub"
                } else {
                    "Enable & Start"
                },
                s,
                opaque,
                cx,
                |v, cx| {
                    if v.holyarrs_status.reachable {
                        v.router.navigate(
                            ShellRoute::MediaHub(atrium_shell::router::MediaTab::ContinueWatching),
                            Instant::now(),
                        );
                        cx.notify();
                    } else {
                        v.start_holyarrs_async(cx);
                    }
                },
            ))
            .child(
                self.setting_value_row(
                    "cpu",
                    "Hardware Video Decode",
                    self.hwaccel_label
                        .as_deref()
                        .unwrap_or("Auto (VA-API / QSV / NVDEC)"),
                    s,
                    opaque,
                    cx,
                    |_v, _cx| {},
                ),
            )
    }

    fn render_settings_anticheat(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let readiness = self
            .eac_diag
            .as_ref()
            .map(|d| {
                if d.ready {
                    "Hardware Ready".to_string()
                } else {
                    format!("{} check(s) require attention", d.failed_count)
                }
            })
            .unwrap_or_else(|| "Run check to inspect Secure Boot, TPM 2.0, and IOMMU".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Anti-Cheat Mode (EAC Linux v2)"))
            .child(self.setting_action_row(
                "shield",
                "Guided Anti-Cheat Setup",
                readiness,
                "Open Wizard",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::EacMode, Instant::now());
                    v.focus.reset_to("eac:enable");
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "shield",
                "Auto-Switch on Protected Games",
                None,
                self.wizard.flags.guided_eac_v2,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("guided_eac_v2", cx),
            ))
    }

    fn render_settings_ai(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tier = self
            .couch_ai_tier_label
            .clone()
            .unwrap_or_else(|| "Ternary Bonsai 2 4B (PQ2_0 MTP)".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Couch AI Assistant"))
            .child(self.setting_toggle_row(
                "mic",
                "Enable Local Voice Control",
                Some("Automatically unloads VRAM when a game launches"),
                self.wizard.flags.couch_ai,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("couch_ai", cx),
            ))
            .child(self.setting_value_row(
                "waveform",
                "Selected Model Tier",
                &tier,
                s,
                opaque,
                cx,
                |_v, _cx| {},
            ))
    }

    fn render_settings_downloads(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(10.0))
                    .child(components::action_badge(UiAction::PrevTab, &self.input, s))
                    .children(DownloadsSettingsSubTab::ALL.into_iter().enumerate().map(
                        |(ti, tab)| {
                            let active = tab == self.downloads_sub_tab;
                            let fid = format!("settings:downloads_tab:{ti}");
                            let focused = self.focus.is_focused(&fid);
                            components::apply_focus_border(
                                components::apply_selected_surface(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.downloads_sub_tab = tab;
                                                v.focus.set(format!("settings:downloads_tab:{ti}"));
                                                cx.notify();
                                            }),
                                        )
                                        .text_size(s.px(14.0))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            theme::text_primary()
                                        } else {
                                            theme::text_secondary()
                                        })
                                        .child(tab.label()),
                                    active && !focused,
                                    opaque,
                                ),
                                focused,
                            )
                        },
                    ))
                    .child(components::action_badge(UiAction::NextTab, &self.input, s)),
            )
            .child(match self.downloads_sub_tab {
                DownloadsSettingsSubTab::Debrid => self
                    .render_settings_debrid_tab(s, opaque, cx)
                    .into_any_element(),
                DownloadsSettingsSubTab::SeedingAndStorage => self
                    .render_settings_seeding_tab(s, opaque, cx)
                    .into_any_element(),
            })
    }

    fn render_settings_debrid_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        const FALLBACK_PROVIDERS: [(&str, &str); 4] = [
            ("torbox", "TorBox"),
            ("real_debrid", "Real-Debrid"),
            ("all_debrid", "AllDebrid"),
            ("premiumize", "Premiumize"),
        ];

        let token_display = if self.debrid_token_input.is_empty() {
            "Paste API token for selected provider…".to_string()
        } else if self.debrid_token_focused {
            format!("{}|", "•".repeat(self.debrid_token_input.len().min(32)))
        } else {
            "•".repeat(self.debrid_token_input.len().min(32))
        };

        let active_label = FALLBACK_PROVIDERS
            .iter()
            .find(|(k, _)| *k == self.debrid_active_provider)
            .map(|(_, l)| *l)
            .unwrap_or("TorBox");

        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Debrid Services"))
            .child(
                s.caption_meta(div()).child(
                    "Tokens are stored locally in ~/.config/atrium/debrid.json with 0600 permissions and used to unrestrict magnets & 1fichier links.",
                ),
            )
            .children(FALLBACK_PROVIDERS.chunks(2).map(|pair| {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(pair.iter().map(|(id_key, label)| {
                        let st = self
                            .debrid_providers
                            .iter()
                            .find(|p| p.provider.eq_ignore_ascii_case(id_key));
                        let configured = st.is_some_and(|p| p.configured);
                        let enabled = st.is_some_and(|p| p.enabled);
                        let masked = st
                            .map(|p| p.masked_token.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "Not configured".to_string());
                        let selected = self.debrid_active_provider == *id_key;
                        let test_msg = self.debrid_test_results.get(*id_key);
                        let select_key = (*id_key).to_string();
                        let toggle_key = (*id_key).to_string();
                        let test_key = (*id_key).to_string();

                        components::apply_selected_surface(
                            components::glass_surface(GlassVariant::Card, s, opaque)
                                .flex_1()
                                .min_w_0()
                                .p(s.px(18.0))
                                .flex()
                                .flex_col()
                                .gap(s.px(10.0))
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.debrid_active_provider = select_key.clone();
                                        cx.notify();
                                    }),
                                ),
                            selected,
                            opaque,
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(8.0))
                                        .child(s.title_card(div()).child(*label))
                                        .child(components::badge_pill(
                                            if configured && enabled {
                                                "Active"
                                            } else if configured {
                                                "Saved"
                                            } else {
                                                "Off"
                                            },
                                            configured && enabled,
                                            s,
                                        )),
                                )
                                .child(
                                    div()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.toggle_debrid_provider(
                                                    toggle_key.clone(),
                                                    !enabled,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(components::monochrome_toggle(enabled, false, s)),
                                ),
                        )
                        .child(
                            s.caption_meta(div())
                                .font_features(theme::tabular_nums())
                                .truncate()
                                .child(if let Some(res) = test_msg {
                                    res.message.clone()
                                } else {
                                    masked
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .child(
                                    components::glass_pill_button(
                                        "Test Connection",
                                        None,
                                        false,
                                        s,
                                        opaque,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.test_active_debrid(test_key.clone(), cx);
                                        }),
                                    ),
                                ),
                        )
                    }))
            }))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .p(s.px(18.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .child(
                        s.micro_label(div())
                            .child(format!("SET API TOKEN  •  {}", active_label.to_uppercase())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .child(
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .flex_1()
                                        .min_w_0()
                                        .h(s.px(40.0))
                                        .px(s.px(16.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.debrid_token_focused = true;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(13.0))
                                                .text_color(if self.debrid_token_input.is_empty() {
                                                    theme::text_muted()
                                                } else {
                                                    theme::text_primary()
                                                })
                                                .child(token_display),
                                        ),
                                    self.debrid_token_focused,
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Save Token",
                                    None,
                                    false,
                                    false,
                                    s,
                                )
                                .flex_none()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.save_active_debrid_token(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_settings_seeding_tab(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Seeding, Extraction & Storage"))
            .child(self.setting_toggle_row(
                "download",
                "Stop Seeding on Complete",
                Some("Automatically pause BitTorrent transfers once 100% downloaded"),
                self.stop_seeding_on_complete,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_seeding_policy(cx),
            ))
            .child(self.setting_toggle_row(
                "hard-drive",
                "Auto-Extract Archives",
                Some("Run 7-Zip / unrar automatically and detect game executables"),
                self.auto_extract_archives,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.auto_extract_archives = !v.auto_extract_archives;
                    cx.notify();
                },
            ))
            .child(self.setting_action_row(
                "hard-drive",
                "Default Download Folder",
                "Shared downloads & archives under ~/Games/Downloads".to_string(),
                "Open Queue",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::Downloads, Instant::now());
                    v.focus.reset_to("downloads:pause");
                    cx.notify();
                },
            ))
            .child(self.setting_action_row(
                "link",
                "Browser Source Links",
                "Register hydralauncher:// and atrium:// one-click source handler".to_string(),
                "Register Handler",
                s,
                opaque,
                cx,
                |v, cx| v.register_uri_handler(cx),
            ))
    }

    fn render_settings_system(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("System & Storage"))
            .child(self.setting_action_row(
                "download",
                "Downloads & Shared Storage",
                format!("{} GB free", self.telemetry.storage_free_gb),
                "Open Manager",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::Downloads, Instant::now());
                    v.focus.reset_to("downloads:pause");
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "desktop",
                "Desktop Mode",
                Some("One-click switch to Atrium Desktop"),
                self.wizard.flags.desktop_mode,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("desktop_mode", cx),
            ))
            .child(self.setting_toggle_row(
                "windows",
                "Windows Mode",
                Some("On-demand Windows VM for 4K DRM streaming"),
                self.wizard.flags.windows_mode,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("windows_mode", cx),
            ))
            .child(self.setting_value_row(
                "gauge",
                "Power Profile",
                self.power_profile,
                s,
                opaque,
                cx,
                |v, cx| {
                    let next = match v.power_profile {
                        "quiet" => "balanced",
                        "balanced" => "performance",
                        _ => "quiet",
                    };
                    v.set_power_profile(next, cx);
                },
            ))
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_toggle_row(
        &self,
        icon: &str,
        title: &str,
        subtitle: Option<&str>,
        enabled: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::apply_pointer_hover(
            components::glass_surface(GlassVariant::Card, s, opaque)
                .w_full()
                .min_h(s.px(66.0))
                .px(s.px(22.0))
                .py(s.px(14.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .cursor_pointer(),
            self.input.is_pointer_mode(),
            opaque,
        )
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |v, _, _, cx| on_toggle(v, cx)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(14.0))
                .child(theme::icon_svg(icon, s.px(20.0), false))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(s.px(2.0))
                        .child(
                            div()
                                .text_size(s.px(16.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(title.to_string()),
                        )
                        .when(subtitle.is_some(), |d| {
                            d.child(
                                s.caption_meta(div())
                                    .child(subtitle.unwrap_or_default().to_string()),
                            )
                        }),
                ),
        )
        .child(components::monochrome_toggle(enabled, false, s))
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_value_row(
        &self,
        icon: &str,
        title: &str,
        value: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::apply_pointer_hover(
            components::glass_surface(GlassVariant::Card, s, opaque)
                .w_full()
                .h(s.px(66.0))
                .px(s.px(22.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .cursor_pointer(),
            self.input.is_pointer_mode(),
            opaque,
        )
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |v, _, _, cx| on_click(v, cx)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(14.0))
                .child(theme::icon_svg(icon, s.px(20.0), false))
                .child(
                    div()
                        .text_size(s.px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(title.to_string()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(8.0))
                .child(
                    div()
                        .text_size(s.px(15.0))
                        .font_weight(FontWeight::MEDIUM)
                        .font_features(theme::tabular_nums())
                        .text_color(theme::text_primary())
                        .child(value.to_string()),
                )
                .child(theme::icon_svg("chevron-down", s.px(16.0), false)),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_action_row(
        &self,
        icon: &str,
        title: &str,
        subtitle: String,
        action_label: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .w_full()
            .min_h(s.px(68.0))
            .px(s.px(22.0))
            .py(s.px(14.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(14.0))
                    .child(theme::icon_svg(icon, s.px(20.0), false))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(2.0))
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(title.to_string()),
                            )
                            .child(s.caption_meta(div()).child(subtitle)),
                    ),
            )
            .child(
                components::glass_pill_button(action_label, None, false, s, opaque)
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| on_click(v, cx)),
                    ),
            )
    }
}
