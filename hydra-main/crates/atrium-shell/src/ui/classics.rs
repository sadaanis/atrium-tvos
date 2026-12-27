//! Phase 8 — Hydra Classics UI: 7 First-Class Emulators, Native PC Recomps,
//! Grouped ROM Library, PS2 Memory Card Manager, shadPS4 `.pkg` Installer,
//! ROM Rematch Search, and Recomp Owned-ROM Verification Modals.

use atrium_shell::router::ClassicsSubTab;
use atrium_shell::tvd_client::DiscEntry;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_classics_subtab_strip(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(s.px(8.0))
            .children(ClassicsSubTab::ALL.into_iter().map(|st| {
                let active = self.classics_sub_tab == st;
                let base = if active {
                    div()
                        .bg(theme::text_primary())
                        .text_color(gpui::rgb(theme::BG_BASE))
                } else {
                    components::glass_surface(GlassVariant::Pill, s, opaque)
                        .text_color(theme::text_secondary())
                };
                base.px(s.px(16.0))
                    .py(s.px(7.0))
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
                            v.classics_sub_tab = st;
                            if st == ClassicsSubTab::Emulators || st == ClassicsSubTab::Recomps {
                                v.refresh_emulators_async(cx);
                            }
                            cx.notify();
                        }),
                    )
                    .child(st.label())
            }))
    }

    pub(crate) fn render_classics_emulators_view(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("classics-emulators-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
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
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_page(div()).child("Classics Emulators"))
                            .child(s.caption_meta(div()).child(
                                "Auto-detected binaries, Flatpaks & AppImages with fullscreen Gamescope launch and InputPlumber profiles.",
                            )),
                    )
                    .child(
                        components::glass_pill_button(
                            "Refresh",
                            Some("refresh"),
                            false,
                            s,
                            opaque,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.refresh_emulators_async(cx);
                            }),
                        ),
                    ),
            )
            .child(if self.emulators.is_empty() {
                components::empty_state_card(
                    "gamepad",
                    "Connecting to Emulator Service…",
                    "Ensure atrium-tvd is running to detect DuckStation, PCSX2, RPCS3, shadPS4, PPSSPP, Dolphin & RetroArch.",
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
                    .gap(s.gutter_sm())
                    .pb(s.px(18.0))
                    .children(self.emulators.chunks(2).map(|pair| {
                        let pad = 2usize.saturating_sub(pair.len());
                        div()
                            .w_full()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(pair.iter().map(|emu| {
                                let eid_install = emu.id.clone();
                                let is_pcsx2 = emu.id == "pcsx2";
                                let is_shadps4 = emu.id == "shadps4";
                                let status_badge = if emu.installed {
                                    format!("Installed • {}", emu.install_source)
                                } else {
                                    "Not Installed".to_string()
                                };
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .min_w_0()
                                    .p(s.px(20.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .gap(s.px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(8.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(s.px(10.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(10.0))
                                                            .child(theme::icon_svg(
                                                                "gamepad",
                                                                s.px(20.0),
                                                                emu.installed,
                                                            ))
                                                            .child(
                                                                s.title_card(div())
                                                                    .child(emu.name.clone()),
                                                            ),
                                                    )
                                                    .child(components::badge_pill(
                                                        &status_badge,
                                                        emu.installed,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .gap(s.px(6.0))
                                                    .child(components::badge_pill(
                                                        &emu.systems_label,
                                                        false,
                                                        s,
                                                    ))
                                                    .child(components::badge_pill(
                                                        &emu.input_profile,
                                                        false,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .child(emu.description.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .justify_end()
                                            .gap(s.px(8.0))
                                            .when(is_pcsx2, |d| {
                                                d.child(
                                                    components::glass_pill_button(
                                                        "Memory Cards",
                                                        Some("hard-drive"),
                                                        false,
                                                        s,
                                                        opaque,
                                                    )
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(|v, _, _, cx| {
                                                            v.open_ps2_memcards_modal(None, cx);
                                                        }),
                                                    ),
                                                )
                                            })
                                            .when(is_shadps4, |d| {
                                                d.child(
                                                    components::glass_pill_button(
                                                        "Install .pkg",
                                                        Some("plus"),
                                                        false,
                                                        s,
                                                        opaque,
                                                    )
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(|v, _, _, cx| {
                                                            v.open_ps4_pkg_modal(cx);
                                                        }),
                                                    ),
                                                )
                                            })
                                            .child(if emu.installed {
                                                components::glass_pill_button(
                                                    "Installed",
                                                    Some("check-circle"),
                                                    false,
                                                    s,
                                                    opaque,
                                                )
                                                .into_any_element()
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
                                                        v.install_emulator_async(
                                                            eid_install.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .into_any_element()
                                            }),
                                    )
                            }))
                            .children((0..pad).map(|_| div().flex_1().min_w_0().into_any_element()))
                    }))
                    .into_any_element()
            })
    }

    pub(crate) fn render_classics_recomps_view(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("classics-recomps-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(s.px(4.0))
                    .child(s.title_page(div()).child("Native PC Recomps"))
                    .child(s.caption_meta(div()).child(
                        "Community static recompilations driven by ~/.config/atrium/recomps.json. Bring your own legally owned ROM or disc dump.",
                    )),
            )
            .child(if self.recomps.is_empty() {
                components::empty_state_card(
                    "cpu",
                    "No Recomp Manifest Loaded",
                    "Connect atrium-tvd to seed community PC recompilations.",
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
                    .gap(s.gutter_sm())
                    .pb(s.px(18.0))
                    .children(self.recomps.chunks(2).map(|pair| {
                        let pad = 2usize.saturating_sub(pair.len());
                        div()
                            .w_full()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(pair.iter().map(|rc| {
                                let slug_inst = rc.slug.clone();
                                let slug_rom = rc.slug.clone();
                                let slug_launch = rc.slug.clone();
                                let exts = rc.required_extensions.join(", ");
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .min_w_0()
                                    .p(s.px(20.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .gap(s.px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(6.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(s.px(10.0))
                                                    .child(
                                                        s.title_card(div())
                                                            .truncate()
                                                            .child(rc.name.clone()),
                                                    )
                                                    .child(components::badge_pill(
                                                        if rc.verified {
                                                            "ROM Verified"
                                                        } else if rc.installed {
                                                            "Installed"
                                                        } else {
                                                            &rc.source_console
                                                        },
                                                        rc.installed || rc.verified,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .child(rc.description.clone()),
                                            )
                                            .child(
                                                s.caption_meta(div()).child(format!(
                                                    "{}  •  Requires: {exts}",
                                                    rc.github_repo
                                                )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .justify_end()
                                            .gap(s.px(8.0))
                                            .child(
                                                components::glass_pill_button(
                                                    if rc.verified {
                                                        "Change ROM"
                                                    } else {
                                                        "Select Owned ROM"
                                                    },
                                                    Some("hard-drive"),
                                                    false,
                                                    s,
                                                    opaque,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.open_recomp_rom_modal(
                                                            slug_rom.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                            )
                                            .child(if rc.installed {
                                                components::primary_pill_button(
                                                    "Launch Native",
                                                    Some("play"),
                                                    false,
                                                    false,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.launch_recomp_async(
                                                            slug_launch.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .into_any_element()
                                            } else {
                                                components::primary_pill_button(
                                                    "Install Release",
                                                    Some("download"),
                                                    false,
                                                    false,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.install_recomp_async(
                                                            slug_inst.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .into_any_element()
                                            }),
                                    )
                            }))
                            .children((0..pad).map(|_| div().flex_1().min_w_0().into_any_element()))
                    }))
                    .into_any_element()
            })
    }

    pub(crate) fn render_classics_roms_view(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let root_disp = if self.rom_root_input.is_empty() {
            "~/Games/ROMs".to_string()
        } else if self.rom_root_focused {
            format!("{}|", self.rom_root_input)
        } else {
            self.rom_root_input.clone()
        };

        div()
            .id("classics-roms-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .flex_none()
                    .p(s.px(16.0))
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
                                        v.rom_root_focused = true;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(theme::text_primary())
                                        .child(root_disp),
                                ),
                            self.rom_root_focused,
                        ),
                    )
                    .child(
                        components::primary_pill_button(
                            "Scan ROMs",
                            Some("search"),
                            false,
                            false,
                            s,
                        )
                        .flex_none()
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.scan_roms_async(cx);
                            }),
                        ),
                    ),
            )
            .child(if self.scanned_roms.is_empty() {
                components::empty_state_card(
                    "gamepad",
                    "No ROMs Scanned Yet",
                    "Place ROMs inside ~/Games/ROMs/<system>/ (ps1, ps2, ps3, psp, gc, wii, nes, snes, n64, gba, genesis, saturn, dreamcast) and click Scan ROMs.",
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
                    .pb(s.px(18.0))
                    .children(self.scanned_roms.iter().map(|r| {
                        let discs: Vec<DiscEntry> =
                            serde_json::from_str(&r.discs_json).unwrap_or_default();
                        let disc_count = discs.len().max(1);
                        let active_disc = (r.active_disc_idx as usize).min(disc_count - 1);
                        let rom_id_play = r.id.clone();
                        let rom_id_disc = r.id.clone();
                        let rom_id_rematch = r.id.clone();
                        let rom_id_mc = r.id.clone();
                        let rom_sys = r.system.clone();
                        let rom_title = r
                            .matched_title
                            .clone()
                            .unwrap_or_else(|| r.title.clone());
                        let rom_q = rom_title.clone();
                        let is_ps2 = r.system.eq_ignore_ascii_case("ps2");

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
                                                    .child(rom_title.clone()),
                                            )
                                            .child(components::badge_pill(
                                                &r.system.to_ascii_uppercase(),
                                                true,
                                                s,
                                            ))
                                            .when(r.region.is_some(), |d| {
                                                d.child(components::badge_pill(
                                                    r.region.as_deref().unwrap_or_default(),
                                                    false,
                                                    s,
                                                ))
                                            })
                                            .when(disc_count > 1, |d| {
                                                d.child(components::badge_pill(
                                                    &format!(
                                                        "Disc {}/{}",
                                                        active_disc + 1,
                                                        disc_count
                                                    ),
                                                    false,
                                                    s,
                                                ))
                                            }),
                                    )
                                    .child(
                                        s.caption_meta(div()).child(format!(
                                            "Emulator: {}{}",
                                            r.emulator_id,
                                            r.ps2_memcard
                                                .as_deref()
                                                .map(|m| format!("  •  Card: {m}"))
                                                .unwrap_or_default()
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(8.0))
                                    .when(disc_count > 1, |d| {
                                        let next_d = ((active_disc + 1) % disc_count) as u32;
                                        d.child(
                                            components::glass_pill_button(
                                                "Swap Disc",
                                                Some("refresh"),
                                                false,
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.swap_rom_disc_async(
                                                        rom_id_disc.clone(),
                                                        next_d,
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        )
                                    })
                                    .when(is_ps2, |d| {
                                        d.child(
                                            components::glass_pill_button(
                                                "PS2 Card",
                                                Some("hard-drive"),
                                                false,
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.open_ps2_memcards_modal(
                                                        Some(rom_id_mc.clone()),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        )
                                    })
                                    .child(
                                        components::glass_pill_button(
                                            "Rematch",
                                            Some("search"),
                                            false,
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.open_rom_rematch_modal(
                                                    rom_id_rematch.clone(),
                                                    rom_sys.clone(),
                                                    rom_q.clone(),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::primary_pill_button(
                                            "Play",
                                            Some("play"),
                                            false,
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.launch_rom_async(rom_id_play.clone(), cx);
                                            }),
                                        ),
                                    ),
                            )
                    }))
                    .into_any_element()
            })
    }

    pub(crate) fn render_ps2_memcards_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name_disp = if self.ps2_mc_name_input.is_empty() {
            "New card name (e.g. Slot1_Action)".to_string()
        } else if self.ps2_mc_name_focused {
            format!("{}|", self.ps2_mc_name_input)
        } else {
            self.ps2_mc_name_input.clone()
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
                    .w(s.px(780.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(760.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .child(s.title_page(div()).child("PS2 Memory Card Manager"))
                                    .child(s.caption_meta(div()).child(
                                        "Create formatted .ps2 cards, inspect PCSX2 slots, back up saves, or assign per game.",
                                    )),
                            )
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.ps2_memcards_modal_open = false;
                                            v.ps2_mc_name_focused = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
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
                                                v.ps2_mc_name_focused = true;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(13.0))
                                                .text_color(if self.ps2_mc_name_input.is_empty() {
                                                    theme::text_muted()
                                                } else {
                                                    theme::text_primary()
                                                })
                                                .child(name_disp),
                                        ),
                                    self.ps2_mc_name_focused,
                                ),
                            )
                            .child(
                                components::primary_pill_button("Create 8 MB", Some("plus"), false, false, s)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.create_ps2_memcard_async(8, cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::glass_pill_button("Create 32 MB", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.create_ps2_memcard_async(32, cx);
                                        }),
                                    ),
                            ),
                    )
                    .child(if self.ps2_memcards.is_empty() {
                        components::empty_state_card(
                            "hard-drive",
                            "No PS2 Memory Cards Found",
                            "Enter a name above and click Create 8 MB or Create 32 MB to initialize a formatted .ps2 card.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("ps2-memcards-scroll")
                            .flex_1()
                            .min_h(s.px(160.0))
                            .max_h(s.px(380.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .children(self.ps2_memcards.iter().map(|mc| {
                                let bpath = mc.path.clone();
                                let cname = mc.name.clone();
                                let target_rom = self.ps2_mc_target_rom_id.clone();
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(16.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(2.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(8.0))
                                                    .child(s.title_card(div()).child(mc.name.clone()))
                                                    .child(components::badge_pill(
                                                        &format!("{} MB", mc.size_mb),
                                                        false,
                                                        s,
                                                    ))
                                                    .child(components::badge_pill(
                                                        if mc.formatted { "Formatted" } else { "Raw" },
                                                        mc.formatted,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .truncate()
                                                    .child(mc.path.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .flex()
                                            .flex_row()
                                            .gap(s.px(8.0))
                                            .when(target_rom.is_some(), |d| {
                                                let rid = target_rom.clone().unwrap_or_default();
                                                d.child(
                                                    components::primary_pill_button(
                                                        "Assign", None, false, false, s,
                                                    )
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(move |v, _, _, cx| {
                                                            v.assign_ps2_memcard_async(
                                                                rid.clone(),
                                                                cname.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    ),
                                                )
                                            })
                                            .child(
                                                components::glass_pill_button(
                                                    "Backup", None, false, s, opaque,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.backup_ps2_memcard_async(
                                                            bpath.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
    }

    pub(crate) fn render_ps4_pkg_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let base_disp = if self.ps4_base_pkg_input.is_empty() {
            "/path/to/base-game.pkg".to_string()
        } else if self.ps4_base_pkg_focused {
            format!("{}|", self.ps4_base_pkg_input)
        } else {
            self.ps4_base_pkg_input.clone()
        };
        let upd_disp = if self.ps4_update_pkg_input.is_empty() {
            "Optional: /path/to/update-patch.pkg".to_string()
        } else if self.ps4_update_pkg_focused {
            format!("{}|", self.ps4_update_pkg_input)
        } else {
            self.ps4_update_pkg_input.clone()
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
                    .w(s.px(760.0))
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
                            .child(s.title_page(div()).child("shadPS4 .pkg Installer"))
                            .child(s.caption_meta(div()).child(
                                "Validates PS4 PKG magic (0x7FCNT) and verifies matching Title IDs for Base + Update/Patch files.",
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
                                        v.ps4_base_pkg_focused = true;
                                        v.ps4_update_pkg_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(if self.ps4_base_pkg_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(base_disp),
                                ),
                            self.ps4_base_pkg_focused,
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
                                        v.ps4_update_pkg_focused = true;
                                        v.ps4_base_pkg_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.0))
                                        .text_color(if self.ps4_update_pkg_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(upd_disp),
                                ),
                            self.ps4_update_pkg_focused,
                        ),
                    )
                    .when(self.ps4_pkg_status_text.is_some(), |d| {
                        d.child(
                            components::glass_surface(GlassVariant::Card, s, opaque)
                                .w_full()
                                .px(s.px(16.0))
                                .py(s.px(12.0))
                                .child(
                                    s.caption_meta(div())
                                        .text_color(theme::text_primary())
                                        .child(self.ps4_pkg_status_text.clone().unwrap_or_default()),
                                ),
                        )
                    })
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
                                            v.ps4_pkg_modal_open = false;
                                            v.ps4_base_pkg_focused = false;
                                            v.ps4_update_pkg_focused = false;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Inspect Base", None, false, s, opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.inspect_ps4_pkg_async(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Install to shadPS4",
                                    Some("download"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.install_ps4_pkg_async(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    pub(crate) fn render_rom_rematch_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let q_disp = if self.rom_rematch_query.is_empty() {
            "Search exact game title…".to_string()
        } else if self.rom_rematch_focused {
            format!("{}|", self.rom_rematch_query)
        } else {
            self.rom_rematch_query.clone()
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
                    .w(s.px(720.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(700.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(s.title_page(div()).child("Rematch Game Metadata"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(s.px(10.0))
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .flex_1()
                                    .h(s.px(40.0))
                                    .px(s.px(16.0))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.rom_rematch_focused = true;
                                            cx.notify();
                                        }),
                                    )
                                    .child(div().truncate().text_size(s.px(13.0)).child(q_disp)),
                                self.rom_rematch_focused,
                            ))
                            .child(
                                components::primary_pill_button(
                                    "Search",
                                    Some("search"),
                                    false,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.search_rom_rematch_async(cx);
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("rematch-candidates-scroll")
                            .flex_1()
                            .min_h(s.px(120.0))
                            .max_h(s.px(360.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .children(self.rom_rematch_candidates.iter().map(|c| {
                                let title = c.title.clone();
                                let art = c.box_art_url.clone();
                                let lbid = c.launchbox_id.clone().unwrap_or_default();
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(16.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(s.title_card(div()).child(c.title.clone()))
                                            .child(s.caption_meta(div()).child(c.platform.clone())),
                                    )
                                    .child(
                                        components::primary_pill_button(
                                            "Apply Match",
                                            None,
                                            false,
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.apply_rom_rematch_async(
                                                    title.clone(),
                                                    art.clone(),
                                                    lbid.clone(),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                            })),
                    )
                    .child(
                        div().flex().justify_end().child(
                            components::glass_pill_button("Close", None, false, s, opaque)
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.rom_rematch_modal_open = false;
                                        v.rom_rematch_focused = false;
                                        cx.notify();
                                    }),
                                ),
                        ),
                    ),
            )
    }

    pub(crate) fn render_recomp_rom_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let disp = if self.recomp_rom_path_input.is_empty() {
            "/path/to/your-legally-owned-rom-or-iso".to_string()
        } else if self.recomp_rom_path_focused {
            format!("{}|", self.recomp_rom_path_input)
        } else {
            self.recomp_rom_path_input.clone()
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
                    .w(s.px(680.0))
                    .max_w(gpui::relative(0.92))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(s.title_page(div()).child("Verify Owned ROM / Disc"))
                    .child(s.caption_meta(div()).child(
                        "Computes a local SHA-256 fingerprint and checks file extension before enabling native launch.",
                    ))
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
                                        v.recomp_rom_path_focused = true;
                                        cx.notify();
                                    }),
                                )
                                .child(div().truncate().text_size(s.px(13.0)).child(disp)),
                            self.recomp_rom_path_focused,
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
                                            v.recomp_rom_modal_open = false;
                                            v.recomp_rom_path_focused = false;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Verify & Save",
                                    Some("check-circle"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.verify_recomp_rom_async(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }
}
