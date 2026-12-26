//! Screen 9 — Greeter Sign-In (`--greeter`, Match Reference 9) &
//! Screen 14 — Create Console Profile (2-step real provisioning flow, zero Steam/Epic buttons!).
//!
//! Fixes:
//! - Persistent `profiles::ConsoleProfile` store (never invents placeholder profiles).
//! - Each of the 4 cards routes strictly to its exact matching `ProfileKind`.
//! - Selecting a profile type opens a real Step 2 setup modal (username entry + optional 4-button
//!   PIN + type-specific auth: real Ed25519 iroh/Nostr keygen for `Atrium ID`, Hydra handle for
//!   `Hydra`, or `/home/<user>` local Linux user preview via `UserManager`).

use std::time::Instant;

use atrium_ipc::ProfileKind;
use atrium_shell::router::ShellRoute;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::{AtriumShellView, CreateProfileStep};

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
            .child(theme::ambient_backdrop_dynamic(None, 0.0, true, opaque))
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
                                            let fid = format!("greeter:profile:{idx}");
                                            let focused = self.focus.is_focused(&fid);
                                            let name_clone = prof.display_name.clone();
                                            let pill = prof.provider_pill();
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
                                                                .child(prof.display_name.clone()),
                                                        )
                                                        .child(components::badge_pill(
                                                            pill, false, s,
                                                        )),
                                                ),
                                                focused,
                                            )
                                        },
                                    ))
                                    // Add Profile card
                                    .child({
                                        let focused = self.focus.is_focused("greeter:add");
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
                                                    v.create_profile_step =
                                                        CreateProfileStep::PickKind;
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
                &[
                    ActionPrompt::new(UiAction::Confirm, "Sign In"),
                    ActionPrompt::new(UiAction::Search, "Add Profile"),
                ],
                &self.input,
                true,
                s,
                opaque,
            ))
    }

    /// Screen 14 — `Create Console Profile` (strictly ZERO Steam/Epic login buttons).
    pub(crate) fn render_create_profile(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let step = self.create_profile_step;

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_dynamic(None, 0.0, true, opaque))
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
            .child(match step {
                CreateProfileStep::PickKind => self
                    .render_create_profile_picker(s, opaque, cx)
                    .into_any_element(),
                CreateProfileStep::Configure(kind) => self
                    .render_create_profile_form(kind, s, opaque, cx)
                    .into_any_element(),
            })
            .child(components::bottom_minimal_bar(
                None,
                match step {
                    CreateProfileStep::PickKind => {
                        const PROMPTS: &[ActionPrompt] = &[
                            ActionPrompt::new(UiAction::Confirm, "Select"),
                            ActionPrompt::new(UiAction::Back, "Cancel"),
                        ];
                        PROMPTS
                    }
                    CreateProfileStep::Configure(_) => {
                        const PROMPTS: &[ActionPrompt] = &[
                            ActionPrompt::new(UiAction::Confirm, "Create Profile"),
                            ActionPrompt::new(UiAction::Back, "Back"),
                        ];
                        PROMPTS
                    }
                },
                &self.input,
                true,
                s,
                opaque,
            ))
    }

    fn render_create_profile_picker(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let providers = [
            (
                ProfileKind::DecentralizedAtriumId,
                "Atrium ID",
                Some("DECENTRALIZED"),
                "Private peer-to-peer friends, voice chat, and offline messages",
                "key",
            ),
            (
                ProfileKind::Hydra,
                "Hydra Account",
                None,
                "Sign in with your existing Hydra profile and library lists",
                "shield",
            ),
            (
                ProfileKind::Hybrid,
                "Atrium + Hydra",
                None,
                "Combine decentralized Atrium social features with your Hydra profile",
                "link",
            ),
            (
                ProfileKind::Local,
                "Local Profile",
                None,
                "Offline console profile with no external sign-in required",
                "user",
            ),
        ];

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
                        s.body(div())
                            .child("Each profile keeps its own saves, pins, and preferences."),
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
            .child(
                s.caption_meta(div())
                    .text_color(theme::text_muted())
                    .child("Steam and Epic accounts are linked inside your session after sign-in."),
            )
    }

    fn render_provider_row(
        providers: &[(
            ProfileKind,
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
                let (kind, title, pill, desc, icon) = providers[idx];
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
                                v.begin_create_profile(kind, cx);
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

    fn render_create_profile_form(
        &self,
        kind: ProfileKind,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (heading, subtitle, auth_note) = match kind {
            ProfileKind::DecentralizedAtriumId => (
                "Set Up Atrium ID",
                "On-device Ed25519 iroh & Nostr keypair generated privately.",
                self.pending_iroh_id
                    .as_deref()
                    .map(|id| {
                        let short: String = id.chars().take(20).collect();
                        format!("Generated Endpoint ID: {short}…")
                    })
                    .unwrap_or_else(|| "Keypair ready to generate locally.".to_string()),
            ),
            ProfileKind::Hydra => (
                "Link Hydra Account",
                "Connect your Hydra handle for library lists and sync.",
                "Sign-in continues after the profile is created.".to_string(),
            ),
            ProfileKind::Hybrid => (
                "Set Up Atrium + Hydra",
                "Combines your local Atrium ID keypair with a Hydra account.",
                self.pending_iroh_id
                    .as_deref()
                    .map(|id| {
                        let short: String = id.chars().take(20).collect();
                        format!("Endpoint ID: {short}…  •  Hydra link ready")
                    })
                    .unwrap_or_else(|| "Keypair & Hydra link ready.".to_string()),
            ),
            ProfileKind::Local => (
                "Set Up Local Profile",
                "Instant offline Linux console profile with isolated saves.",
                if self.new_profile_name.trim().is_empty() {
                    "Isolated directory: /home/<username>".to_string()
                } else {
                    format!(
                        "Isolated directory: /home/{}",
                        self.new_profile_name.trim().to_ascii_lowercase()
                    )
                },
            ),
        };

        let name_preview = if self.new_profile_name.is_empty() {
            "Type username on keyboard…|".to_string()
        } else {
            format!("{}|", self.new_profile_name)
        };
        let valid_err = self.new_profile_error.clone();

        div()
            .relative()
            .w_full()
            .flex_1()
            .px(s.margin_x())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(620.0))
                    .p(s.px(32.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(6.0))
                            .child(s.title_page(div()).child(heading))
                            .child(s.body(div()).child(subtitle)),
                    )
                    // Username input box (live physical keyboard typing)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .child(s.micro_label(div()).child("PROFILE USERNAME"))
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Inset, s, opaque)
                                    .w_full()
                                    .h(s.px(52.0))
                                    .px(s.px(18.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(s.px(17.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if self.new_profile_name.is_empty() {
                                                theme::text_muted()
                                            } else {
                                                theme::text_primary()
                                            })
                                            .child(name_preview),
                                    )
                                    .when(!self.new_profile_name.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .px(s.px(10.0))
                                                .py(s.px(4.0))
                                                .rounded(s.r_pill())
                                                .bg(theme::surface_elevated(opaque))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|v, _, _, cx| {
                                                        v.new_profile_name.clear();
                                                        v.new_profile_error = None;
                                                        cx.notify();
                                                    }),
                                                )
                                                .text_size(s.px(12.0))
                                                .text_color(theme::text_secondary())
                                                .child("Clear"),
                                        )
                                    }),
                                self.focus.is_focused("create:username"),
                            ))
                            .when(valid_err.is_some(), |d| {
                                d.child(
                                    s.caption_meta(div())
                                        .text_color(theme::text_primary())
                                        .child(valid_err.unwrap_or_default()),
                                )
                            }),
                    )
                    // Optional 4-button PIN toggle
                    .child(
                        components::glass_surface(GlassVariant::Inset, s, opaque)
                            .w_full()
                            .px(s.px(18.0))
                            .py(s.px(14.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.new_profile_pin_enabled = !v.new_profile_pin_enabled;
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(2.0))
                                    .child(
                                        s.body(div())
                                            .text_color(theme::text_primary())
                                            .child("Controller PIN Lock"),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .child("Optional 4-button lock on the Greeter"),
                                    ),
                            )
                            .child(components::monochrome_toggle(
                                self.new_profile_pin_enabled,
                                false,
                                s,
                            )),
                    )
                    // Auth / provisioning summary
                    .child(
                        components::glass_surface(GlassVariant::Inset, s, opaque)
                            .w_full()
                            .px(s.px(18.0))
                            .py(s.px(12.0))
                            .child(s.caption_meta(div()).child(auth_note)),
                    )
                    // Actions
                    .child(
                        div()
                            .pt(s.px(6.0))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(s.px(12.0))
                            .child(
                                components::glass_pill_button("Back", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.create_profile_step = CreateProfileStep::PickKind;
                                            v.new_profile_error = None;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Create Profile",
                                    None,
                                    false,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.commit_new_profile(kind, cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }
}
