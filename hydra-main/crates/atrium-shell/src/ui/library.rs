//! Screen 4 — Library Grid (Pass 1 Two-Renderer Card Architecture).
//!
//! - **Card Type A (Games: Steam, Epic, Hydra, Open Source):** full-bleed `2:3` vertical cover art.
//! - **Card Type B (Apps: Flathub / Media):** crisp centered icon over dark tonal gradient.
//! - Desktop utility Flatpaks (`VS Code`, `VLC`, etc.) live strictly under `Library -> Apps`.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::library_scanner::{InstalledItem, SourceKind};
use atrium_shell::router::{LibraryFilter, LibrarySort, OverlayMode, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

fn matches_library_filter(item: &InstalledItem, filter: LibraryFilter) -> bool {
    match filter {
        LibraryFilter::All | LibraryFilter::Installed => !item.is_desktop_utility,
        LibraryFilter::Steam => item.source == SourceKind::Steam,
        LibraryFilter::Epic => item.source == SourceKind::Epic,
        LibraryFilter::Classics => item.id.starts_with("rom:"),
        LibraryFilter::Recomps => item.id.starts_with("recomp:"),
        LibraryFilter::Apps => item.source == SourceKind::Flathub,
        LibraryFilter::Favorites => item.favorite,
        LibraryFilter::Collections => !item.is_desktop_utility,
    }
}

impl AtriumShellView {
    pub(crate) fn render_library(
        &mut self,
        filter: LibraryFilter,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let mut items: Vec<(usize, InstalledItem)> = self
            .library_items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches_library_filter(item, filter))
            .filter(|(_, item)| {
                if filter == LibraryFilter::Collections
                    && let Some(ref active_col) = self.active_collection_id
                {
                    return self
                        .collection_memberships
                        .get(active_col)
                        .is_some_and(|set| set.contains(&item.id));
                }
                true
            })
            .map(|(i, it)| (i, it.clone()))
            .collect();

        match self.library_sort {
            LibrarySort::Alphabetical => {
                items.sort_by_key(|a| a.1.title.to_lowercase());
            }
            LibrarySort::Size => {
                items.sort_by_key(|a| std::cmp::Reverse(a.1.size_bytes));
            }
            LibrarySort::Source => {
                items.sort_by(|a, b| {
                    a.1.source
                        .label()
                        .cmp(b.1.source.label())
                        .then_with(|| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase()))
                });
            }
        }

        let backdrop_img = items.first().and_then(|(_, item)| {
            item.hero_key
                .as_deref()
                .or(item.cover_key.as_deref())
                .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)))
        });

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_dynamic(
                backdrop_img,
                0.0,
                true,
                opaque,
            ))
            // Header (`68px` at 1080p)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(s.px(68.0))
                    .px(s.margin_x())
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
                            .gap(s.px(20.0))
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
                                    .child(theme::icon_svg("home", s.px(24.0), false)),
                            )
                            .child(theme::icon_svg("library", s.px(24.0), true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .children(LibraryFilter::ALL.into_iter().map(|f| {
                                let active = f == filter;
                                let pill = if active {
                                    div()
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .rounded(s.r_pill())
                                        .bg(theme::surface_cta_primary())
                                        .text_size(s.px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(theme::CTA_TEXT_DARK))
                                        .child(f.label())
                                } else {
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .text_size(s.px(15.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(f.label())
                                };
                                pill.cursor_pointer().on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.router.navigate(ShellRoute::Library(f), Instant::now());
                                        v.focus.reset_to("library:item:0");
                                        cx.notify();
                                    }),
                                )
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(16.0))
                            .child(
                                components::glass_pill_button(
                                    "Scan Drives",
                                    Some("hard-drive"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.open_scan_drives_modal(cx);
                                    }),
                                ),
                            )
                            .child(
                                div()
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
                                    .child(theme::icon_svg("search", s.px(24.0), false)),
                            )
                            .child(
                                components::glass_pill_button(
                                    &format!("Sort: {}", self.library_sort.label()),
                                    Some("sort"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.library_sort = v.library_sort.next();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Greeter, Instant::now());
                                            v.focus.reset_to("greeter:profile:0");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("user", s.px(24.0), false)),
                            ),
                    ),
            )
            // Spacious 5x2 Grid
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(26.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(s.px(22.0))
                    .when(items.is_empty(), |d| {
                        d.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(s.px(18.0))
                                .child(components::empty_state_card(
                                    "library",
                                    if self.library_items.is_empty() {
                                        "No games installed yet"
                                    } else {
                                        "No Items Match This Filter"
                                    },
                                    "Open Store to install Steam, Epic, or Flathub titles.",
                                    s,
                                    opaque,
                                ))
                                .child(
                                    components::primary_pill_button(
                                        "Open Store",
                                        Some("store"),
                                        self.focus.is_focused("library:item:0")
                                            || self.focus.is_focused("library:open_store"),
                                        false,
                                        s,
                                    )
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
                                    ),
                                ),
                        )
                    })
                    .when(filter == LibraryFilter::Collections, |d| {
                        let name_disp = if self.new_collection_input.is_empty() {
                            "New collection name…".to_string()
                        } else if self.new_collection_focused {
                            format!("{}|", self.new_collection_input)
                        } else {
                            self.new_collection_input.clone()
                        };
                        d.child(
                            div()
                                .flex_none()
                                .w_full()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(s.px(8.0))
                                .children(self.collections.iter().map(|col| {
                                    let active =
                                        self.active_collection_id.as_deref() == Some(&col.id);
                                    let cid = col.id.clone();
                                    components::apply_selected_surface(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .px(s.px(16.0))
                                            .py(s.px(6.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.active_collection_id =
                                                        if v.active_collection_id.as_deref()
                                                            == Some(cid.as_str())
                                                        {
                                                            None
                                                        } else {
                                                            Some(cid.clone())
                                                        };
                                                    cx.notify();
                                                }),
                                            )
                                            .text_size(s.px(13.0))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(theme::text_primary())
                                            .child(col.name.clone()),
                                        active,
                                        opaque,
                                    )
                                }))
                                .child(components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .w(s.px(210.0))
                                        .h(s.px(34.0))
                                        .px(s.px(14.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.new_collection_focused = true;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(12.5))
                                                .text_color(
                                                    if self.new_collection_input.is_empty() {
                                                        theme::text_muted()
                                                    } else {
                                                        theme::text_primary()
                                                    },
                                                )
                                                .child(name_disp),
                                        ),
                                    self.new_collection_focused,
                                ))
                                .child(
                                    components::primary_pill_button(
                                        "Add",
                                        Some("plus"),
                                        false,
                                        false,
                                        s,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.create_collection_async(cx);
                                        }),
                                    ),
                                ),
                        )
                    })
                    .when(!items.is_empty(), |d| {
                        let row_count = items.len().div_ceil(5);
                        d.child(
                            div()
                                .id("library-grid-scroll")
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .overflow_y_scroll()
                                .pr(s.px(6.0))
                                .flex()
                                .flex_col()
                                .gap(s.px(22.0))
                                .children((0..row_count).map(|row_idx| {
                                    let start = row_idx * 5;
                                    div().w_full().h(s.px(310.0)).flex_none().flex().child(
                                        Self::render_library_row(
                                            &items,
                                            start..(start + 5),
                                            self.focus.active().as_str(),
                                            s,
                                            cx,
                                        ),
                                    )
                                })),
                        )
                    }),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::SwitchTabs, "Filter"),
                    ActionPrompt::new(UiAction::Confirm, "Launch"),
                    ActionPrompt::new(UiAction::Options, "Manage"),
                    ActionPrompt::new(UiAction::Search, "Search"),
                ],
                &self.input,
                s,
                opaque,
            ))
            .when(self.scan_drives_modal_open, |d| {
                d.child(self.render_scan_drives_modal(s, opaque, cx))
            })
            .when(self.library_context_item.is_some(), |d| {
                d.child(self.render_library_context_modal(s, opaque, cx))
            })
    }

    fn render_library_context_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(orig_idx) = self.library_context_item else {
            return div().into_any_element();
        };
        let Some(item) = self.library_items.get(orig_idx).cloned() else {
            return div().into_any_element();
        };
        let fav_label = if item.favorite {
            "Remove Favorite"
        } else {
            "Add to Favorites"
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
                    .w(s.px(520.0))
                    .p(s.px(24.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .child(s.title_page(div()).truncate().child(item.title.clone()))
                    .child(s.caption_meta(div()).child(format!(
                        "{}  •  {}",
                        item.source.label(),
                        item.size_label
                    )))
                    .child(
                        components::primary_pill_button("Play", Some("play"), false, false, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.library_context_item = None;
                                    v.launch_library_item(orig_idx, cx);
                                }),
                            ),
                    )
                    .child(
                        components::glass_pill_button(
                            "Open Details",
                            Some("info"),
                            false,
                            s,
                            opaque,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.library_context_item = None;
                                v.open_installed_detail(orig_idx, cx);
                            }),
                        ),
                    )
                    .child(
                        components::glass_pill_button(fav_label, Some("star"), false, s, opaque)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.toggle_library_favorite(orig_idx, cx);
                                }),
                            ),
                    )
                    .child(
                        components::glass_pill_button(
                            "Controller Profile",
                            Some("gamepad"),
                            false,
                            s,
                            opaque,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.library_context_item = None;
                                v.open_overlay(OverlayMode::ExpandedSidebar, "sidebar:nav:2", cx);
                            }),
                        ),
                    )
                    .when(!self.collections.is_empty(), |d| {
                        let gid = item.id.clone();
                        d.child(
                            div()
                                .pt(s.px(4.0))
                                .flex()
                                .flex_col()
                                .gap(s.px(6.0))
                                .child(s.micro_label(div()).child("ADD / REMOVE COLLECTION"))
                                .children(self.collections.iter().map(|c| {
                                    let cid = c.id.clone();
                                    let gid_c = gid.clone();
                                    let in_col = self
                                        .collection_memberships
                                        .get(&c.id)
                                        .is_some_and(|set| set.contains(&gid));
                                    components::glass_pill_button(
                                        &format!("{} {}", if in_col { "✓" } else { "+" }, c.name),
                                        None,
                                        false,
                                        s,
                                        opaque,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.toggle_game_collection_async(
                                                cid.clone(),
                                                gid_c.clone(),
                                                cx,
                                            );
                                        }),
                                    )
                                })),
                        )
                    })
                    .child(
                        components::glass_pill_button("Close", None, false, s, opaque)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.library_context_item = None;
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_scan_drives_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let path_display = if self.scan_drive_path_input.is_empty() {
            "/path/to/games/folder".to_string()
        } else if self.scan_drive_path_focused {
            format!("{}|", self.scan_drive_path_input)
        } else {
            self.scan_drive_path_input.clone()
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
                    .w(s.px(920.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(780.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(16.0))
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
                                    .child(s.title_page(div()).child("Scan Drives for Games"))
                                    .child(s.caption_meta(div()).child(
                                        "Auto-discover Steam libraries, Epic (.egstore), and standalone PC games into your library.",
                                    )),
                            )
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_scan_drives_modal(cx);
                                        }),
                                    ),
                            ),
                    )
                    // Detected Mount Points
                    .when(!self.scan_roots.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(s.px(8.0))
                                .children(self.scan_roots.iter().map(|root| {
                                    let rpath = root.path.clone();
                                    let active = self.scan_drive_path_input == root.path;
                                    components::glass_pill_button(
                                        &root.label,
                                        Some("hard-drive"),
                                        active,
                                        s,
                                        opaque,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.scan_drive_path_input = rpath.clone();
                                            v.run_drive_scan(rpath.clone(), cx);
                                        }),
                                    )
                                })),
                        )
                    })
                    // Custom Path Input + Scan Button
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
                                                v.scan_drive_path_focused = true;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(13.0))
                                                .text_color(if self.scan_drive_path_input.is_empty()
                                                {
                                                    theme::text_muted()
                                                } else {
                                                    theme::text_primary()
                                                })
                                                .child(path_display),
                                        ),
                                    self.scan_drive_path_focused,
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    if self.scan_drive_loading {
                                        "Scanning…"
                                    } else {
                                        "Scan"
                                    },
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
                                        let p = v.scan_drive_path_input.clone();
                                        v.run_drive_scan(p, cx);
                                    }),
                                ),
                            ),
                    )
                    // Results List
                    .child(if self.scan_drive_loading {
                        components::empty_state_card(
                            "hard-drive",
                            "Scanning Directory…",
                            "Checking for Steam manifests, Epic .egstore folders, and PC executables.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else if self.scan_discovered.is_empty() {
                        components::empty_state_card(
                            "hard-drive",
                            "No Games Scanned Yet",
                            "Pick a detected drive chip above or enter any folder path and click Scan.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("scan-discovered-scroll")
                            .flex_1()
                            .min_h(s.px(180.0))
                            .max_h(s.px(420.0))
                            .overflow_y_scroll()
                            .pr(s.px(6.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .children(self.scan_discovered.iter().map(|g| {
                                let gid = g.id.clone();
                                let selected = self.scan_selected_ids.contains(&gid);
                                let sub = g
                                    .executable
                                    .clone()
                                    .unwrap_or_else(|| g.install_path.clone());
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(16.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(12.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            if !v.scan_selected_ids.remove(&gid) {
                                                v.scan_selected_ids.insert(gid.clone());
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(if selected {
                                                theme::icon_svg("check-circle", s.px(18.0), true)
                                                    .into_any_element()
                                            } else {
                                                div()
                                                    .size(s.px(18.0))
                                                    .rounded(s.r_pill())
                                                    .border_1()
                                                    .border_color(theme::border_sheen())
                                                    .into_any_element()
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(8.0))
                                                            .child(
                                                                s.title_card(div())
                                                                    .truncate()
                                                                    .child(g.title.clone()),
                                                            )
                                                            .child(components::badge_pill(
                                                                &g.source.to_ascii_uppercase(),
                                                                false,
                                                                s,
                                                            )),
                                                    )
                                                    .child(
                                                        s.caption_meta(div())
                                                            .truncate()
                                                            .child(sub),
                                                    ),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                s.caption_meta(div())
                                    .font_features(theme::tabular_nums())
                                    .child(format!(
                                        "{} selected of {} discovered",
                                        self.scan_selected_ids.len(),
                                        self.scan_discovered.len()
                                    )),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Add Selected to Library",
                                    Some("plus"),
                                    false,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.import_selected_discovered_games(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_library_row(
        items: &[(usize, InstalledItem)],
        range: std::ops::Range<usize>,
        active_focus: &str,
        s: Scale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .w_full()
            .flex()
            .flex_row()
            .gap(s.px(20.0))
            .children(range.map(|slot| {
                let Some((orig_idx, item)) = items.get(slot) else {
                    return div().flex_1().h_full().into_any_element();
                };
                let orig_idx = *orig_idx;
                let fid = format!("library:item:{slot}");
                let focused = active_focus == fid;
                let media = if item.is_app_card() {
                    components::app_icon_tile(
                        item.cover_key.as_deref(),
                        item.source.icon_name(),
                        s.r_cover(),
                        s,
                    )
                    .into_any_element()
                } else {
                    components::async_cover_image(
                        item.cover_key.as_deref(),
                        item.source.icon_name(),
                        s.r_cover(),
                        s,
                    )
                    .into_any_element()
                };

                div()
                    .id(("library-card-hover", orig_idx))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |v, hovered: &bool, _, _| {
                        if *hovered && let Some(it) = v.library_items.get(orig_idx) {
                            let req = AtriumShellView::detail_request_for_installed(it);
                            v.schedule_detail_prefetch(req);
                        }
                    }))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |v, _, _, cx| {
                            v.library_context_item = Some(orig_idx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.open_installed_detail(orig_idx, cx);
                        }),
                    )
                    .child(components::apply_focus_border(
                        div()
                            .relative()
                            .flex_1()
                            .w_full()
                            .rounded(s.r_cover())
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme::border_card())
                            .shadow(theme::card_shadow())
                            .child(media)
                            // Subtle monochrome true-source icon bottom-left
                            .child(
                                div()
                                    .absolute()
                                    .left(s.px(12.0))
                                    .bottom(s.px(12.0))
                                    .size(s.px(28.0))
                                    .rounded(s.r_pill())
                                    .bg(theme::scrim_bottom())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(theme::icon_svg(
                                        item.source.icon_name(),
                                        s.px(15.0),
                                        true,
                                    )),
                            ),
                        focused,
                    ))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .text_size(s.px(16.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .truncate()
                            .child(item.title.clone()),
                    )
                    .into_any_element()
            }))
    }
}
