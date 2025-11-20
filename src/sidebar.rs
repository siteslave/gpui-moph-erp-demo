use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::ActiveTheme as _;
use gpui_component::{Icon, IconName, StyledExt};

/// Trait that a view (host) should implement to allow the shared sidebar
/// to control navigation and (optionally) prepare the settings page.
///
/// Implement this on `ExportView` (and any other top-level view that will host
/// the sidebar). The sidebar builder will create UI and listeners that call
/// these methods to perform navigation.
pub trait SidebarHost {
    /// Set the active page (Dashboard / ExportData / Settings).
    fn set_active_page(&mut self, page: crate::ActivePage);

    /// Initialize settings page when the Settings menu is requested.
    /// The `window` and `cx` are forwarded from the event handler so the host
    /// can create any input states (as done previously in `ExportView`).
    ///
    /// The `where Self: Sized` bound ensures this method can accept a
    /// `Context<Self>` parameter without making the trait object-unsafe.
    fn initialize_settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>)
    where
        Self: Sized;
}

/// Build a sidebar Div that can be reused by multiple views.
///
/// Parameters:
/// - `active_page`: current active page (usually `self.state.active_page`)
/// - `cx`: context for the host view (used to create event listeners)
///
/// The host must implement `SidebarHost` so the generated listeners can call
/// `set_active_page` and `initialize_settings_page`.
pub fn build_sidebar<H: SidebarHost + 'static>(
    active_page: crate::ActivePage,
    cx: &mut Context<H>,
) -> Div {
    // Access theme helper
    let theme = cx.theme();

    // Sidebar container (left column)
    div()
        .flex()
        .flex_col()
        .w(px(240.0))
        .h_full()
        .bg(theme.background)
        .border_r_1()
        .border_color(theme.border)
        .child(
            // Sidebar content area
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .child(
                    // Navigation header
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(theme.muted_foreground)
                        .pb_2()
                        .child("MENU"),
                )
                .child(
                    // Dashboard item
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .when(active_page == crate::ActivePage::Dashboard, |this| {
                            this.bg(theme.primary)
                        })
                        .when(active_page != crate::ActivePage::Dashboard, |this| {
                            this.hover(|s| s.bg(theme.accent))
                        })
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|host, _, _, cx| {
                                host.set_active_page(crate::ActivePage::Dashboard);
                                cx.notify();
                            }),
                        )
                        .child(Icon::new(IconName::LayoutDashboard).size_4().text_color(
                            if active_page == crate::ActivePage::Dashboard {
                                theme.primary_foreground
                            } else {
                                theme.foreground
                            },
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(if active_page == crate::ActivePage::Dashboard {
                                    theme.primary_foreground
                                } else {
                                    theme.foreground
                                })
                                .child("Dashboard"),
                        ),
                )
                .child(
                    // Export Data item
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .when(active_page == crate::ActivePage::ExportData, |this| {
                            this.bg(theme.primary)
                        })
                        .when(active_page != crate::ActivePage::ExportData, |this| {
                            this.hover(|s| s.bg(theme.accent))
                        })
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|host, _, _, cx| {
                                host.set_active_page(crate::ActivePage::ExportData);
                                cx.notify();
                            }),
                        )
                        .child(Icon::new(IconName::Folder).size_4().text_color(
                            if active_page == crate::ActivePage::ExportData {
                                theme.primary_foreground
                            } else {
                                theme.foreground
                            },
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(if active_page == crate::ActivePage::ExportData {
                                    theme.primary_foreground
                                } else {
                                    theme.foreground
                                })
                                .child("Export Data"),
                        ),
                )
                .child(
                    // Settings item
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .when(active_page == crate::ActivePage::Settings, |this| {
                            this.bg(theme.primary)
                        })
                        .when(active_page != crate::ActivePage::Settings, |this| {
                            this.hover(|s| s.bg(theme.accent))
                        })
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            // The settings click needs to call initialize_settings_page.
                            // The listener closure receives (host, event, window, cx).
                            cx.listener(|host, _event, window, cx| {
                                // Forward the provided window reference directly to the host initializer.
                                host.initialize_settings_page(window, cx);
                                host.set_active_page(crate::ActivePage::Settings);
                                cx.notify();
                            }),
                        )
                        .child(Icon::new(IconName::Settings).size_4().text_color(
                            if active_page == crate::ActivePage::Settings {
                                theme.primary_foreground
                            } else {
                                theme.foreground
                            },
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(if active_page == crate::ActivePage::Settings {
                                    theme.primary_foreground
                                } else {
                                    theme.foreground
                                })
                                .child("Settings"),
                        ),
                ),
        )
        .child(
            // Sidebar footer
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .mt_auto()
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Version 1.0.0"),
                ),
        )
}
