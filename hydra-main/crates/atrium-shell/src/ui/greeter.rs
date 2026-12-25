//! Screen 9 — Greeter Sign-In (`--greeter`, Match Reference 9) &
//! Screen 14 — Create Console Profile Picker (strictly zero Steam/Epic buttons!).

use std::time::Instant;

use atrium_shell::router::ShellRoute;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

/// Console profile displayed on Screen 9 (strictly restricted provider pills).
#[derive(Debug, Clone)]
pub struct ConsoleProfile {
    pub name: String,
    pub provider_pill: &'static str,
    pub has_pin: bool,
}

impl AtriumShellView {
    /// Screen 9 — `Who is Playing?` Greeter sign-in view.
    pub(crate) fn render_greeter(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let selected_idx = self.selected_profile_idx.min(self.profiles.len());
        let selected_has_pin = self.profiles.get(selected_idx).is_some_and(|p| p.has_pin);

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(None, 0.0, true, opaque))
            // Minimal header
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
                    .child(
                        div()
                            .text_size(s.px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_features(theme::tabular_nums())
                            .text_color(theme::text_primary())
                            .child(self.telemetry.clock_label.clone()),
                    ),
            )
            // Center profile row
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(32.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(s.px(8.0))
                            .child(s.display_hero(div()).child("Who is Playing?"))
                            .child(s.body(div()).child("Select a profile to continue.")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(s.px(18.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(20.0))
                                    .children(self.profiles.iter().enumerate().map(
                                        |(idx, prof)| {
                                            let focused = selected_idx == idx;
                                            let name_clone = prof.name.clone();
                                            components::apply_focus_border(
                                                components::glass_surface(
                                                    GlassVariant::Panel,
                                                    s,
                                                    opaque,
                                                )
                                                .w(s.px(210.0))
                                                .h(s.px(250.0))
                                                .p(s.px(24.0))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .justify_center()
                                                .gap(s.px(18.0))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.selected_profile_idx = idx;
                                                        v.active_profile = name_clone.clone();
                                                        v.router.navigate(
                                                            ShellRoute::Home,
                                                            Instant::now(),
                                                        );
                                                        v.focus.reset_to("home:hero");
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(
                                                    div()
                                                        .size(s.px(84.0))
                                                        .rounded(s.r_pill())
                                                        .bg(theme::surface_inset())
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(theme::icon_svg(
                                                            "user-solid",
                                                            s.px(44.0),
                                                            focused,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .gap(s.px(8.0))
                                                        .child(
                                                            s.title_card(div())
                                                                .child(prof.name.clone()),
                                                        )
                                                        .child(components::badge_pill(
                                                            prof.provider_pill,
                                                            false,
                                                            s,
                                                        )),
                                                ),
                                                focused,
                                            )
                                        },
                                    ))
                                    // Add Profile card
                                    .child({
                                        let add_idx = self.profiles.len();
                                        let focused = selected_idx == add_idx;
                                        components::apply_focus_border(
                                            components::glass_surface(
                                                GlassVariant::Panel,
                                                s,
                                                opaque,
                                            )
                                            .w(s.px(210.0))
                                            .h(s.px(250.0))
                                            .p(s.px(24.0))
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .justify_center()
                                            .gap(s.px(18.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.router.navigate(
                                                        ShellRoute::CreateProfile,
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("create:0");
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .size(s.px(84.0))
                                                    .rounded(s.r_pill())
                                                    .bg(theme::surface_inset())
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(theme::icon_svg(
                                                        "plus",
                                                        s.px(36.0),
                                                        focused,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(s.px(16.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_secondary())
                                                    .child("Add Profile"),
                                            ),
                                            focused,
                                        )
                                    }),
                            )
                            // Compact 4-dot PIN pill beneath focused PIN-protected card
                            .when(selected_has_pin, |d| {
                                let filled = self.pin_entry.len().min(4);
                                d.child(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .px(s.px(16.0))
                                        .py(s.px(8.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(12.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(s.px(6.0))
                                                .children((0..4usize).map(|i| {
                                                    div()
                                                        .size(s.px(7.0))
                                                        .rounded(s.r_pill())
                                                        .when(i < filled, |dot| {
                                                            dot.bg(theme::text_primary())
                                                        })
                                                        .when(i >= filled, |dot| {
                                                            dot.border_1()
                                                                .border_color(theme::border_sheen())
                                                        })
                                                })),
                                        )
                                        .child(s.caption_meta(div()).child("Enter Controller PIN")),
                                )
                            }),
                    ),
            )
            .child(components::bottom_minimal_bar(
                None,
                &[("A", "Sign In"), ("Y", "Add Profile")],
                true,
                s,
                opaque,
            ))
    }

    /// Screen 14 — `Create Console Profile` (strictly ZERO Steam/Epic login buttons).
    pub(crate) fn render_create_profile(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let providers = [
            (
                "Atrium ID",
                Some("DECENTRALIZED"),
                "Private peer-to-peer friends, voice chat, and offline messages",
                "key",
            ),
            (
                "Hydra Account",
                None,
                "Sign in with your existing Hydra profile and library lists",
                "shield",
            ),
            (
                "Atrium + Hydra",
                None,
                "Combine decentralized Atrium social features with your Hydra profile",
                "link",
            ),
            (
                "Local Profile",
                None,
                "Offline console profile with no external sign-in required",
                "user",
            ),
        ];

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(None, 0.0, true, opaque))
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
                    .child(
                        div()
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
                    .child(
                        div()
                            .text_size(s.px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_features(theme::tabular_nums())
                            .text_color(theme::text_primary())
                            .child(self.telemetry.clock_label.clone()),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(28.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(s.px(8.0))
                            .child(s.display_hero(div()).child("Create Console Profile"))
                            .child(
                                s.body(div()).child(
                                    "Each profile keeps its own saves, pins, and preferences.",
                                ),
                            ),
                    )
                    // 2x2 grid strictly limited to Atrium ID / Hydra / Atrium + Hydra / Local
                    .child(
                        div()
                            .w(s.px(780.0))
                            .flex()
                            .flex_col()
                            .gap(s.gutter_sm())
                            .child(Self::render_provider_row(
                                &providers,
                                0..2,
                                self.focus.active().as_str(),
                                s,
                                opaque,
                                cx,
                            ))
                            .child(Self::render_provider_row(
                                &providers,
                                2..4,
                                self.focus.active().as_str(),
                                s,
                                opaque,
                                cx,
                            )),
                    )
                    .child(s.caption_meta(div()).text_color(theme::text_muted()).child(
                        "Steam and Epic accounts are linked inside your session after sign-in.",
                    )),
            )
            .child(components::bottom_minimal_bar(
                None,
                &[("A", "Select"), ("B", "Cancel")],
                true,
                s,
                opaque,
            ))
    }

    fn render_provider_row(
        providers: &[(
            &'static str,
            Option<&'static str>,
            &'static str,
            &'static str,
        )],
        range: std::ops::Range<usize>,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_row()
            .gap(s.gutter_sm())
            .children(range.map(|idx| {
                let (title, pill, desc, icon) = providers[idx];
                let fid = format!("create:{idx}");
                let focused = active_focus == fid;
                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Panel, s, opaque)
                        .flex_1()
                        .h(s.px(148.0))
                        .p(s.px(24.0))
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(s.px(18.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.create_console_profile(title, cx);
                            }),
                        )
                        .child(div().pt(s.px(4.0)).flex_none().child(theme::icon_svg(
                            icon,
                            s.px(32.0),
                            focused,
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(s.px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(10.0))
                                        .child(s.title_card(div()).child(title))
                                        .when(pill.is_some(), |d| {
                                            d.child(components::badge_pill(
                                                pill.unwrap_or_default(),
                                                true,
                                                s,
                                            ))
                                        }),
                                )
                                .child(s.body(div()).child(desc)),
                        ),
                    focused,
                )
            }))
    }
}
