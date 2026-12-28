use ely_gpui_component::buttons::IconButton;
use ely_gpui_component::motion;
use ely_gpui_component::primitives::{Icon, IconName};
use ely_gpui_component::shell::{drag_region, WindowControls};
use ely_gpui_component::theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize};
use gpui::prelude::*;
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, px, AnyElement, App, Bounds, Div, Entity,
    MouseButton, Role, ScrollHandle, ScrollWheelEvent, Styled, Window,
};

use super::overlays::{anchor_probe, menu_height, menu_panel, PopupKind, PopupSpec, MENU_W};
use super::panels;
use super::HostCtx;
use crate::controller::{BannerAction, Cmd, Controller, HostInfo};
use crate::core::update::UpdateState;
use crate::ui::tab_bar::SlateTabBar;

use crate::ui::metrics::{CONTROLS_RESERVE_W, FADE_W, UPDATE_DOT_INSET, UPDATE_DOT_SIZE};

pub(super) struct TitleBar {
    pub element: AnyElement,
    pub app_overlay: Option<PopupSpec>,
    pub chevron_overlay: Option<PopupSpec>,
    pub picker_overlay: Option<PopupSpec>,
    pub saved_overlay: Option<PopupSpec>,
    pub tab_menu_overlay: Option<PopupSpec>,
}

pub(super) fn build(
    ctx: &mut HostCtx,
    tab_bar: SlateTabBar,
    titlebar_h: gpui::Rems,
    bg: gpui::Hsla,
    tab_scroll: &ScrollHandle,
) -> TitleBar {
    let controller = ctx.controller.clone();
    let info = ctx.info;

    let (menu_wrap, app_overlay) = menu_trigger(ctx);

    let (tab_overflow, chevron_overlay) = panels::tab_overflow(ctx);
    let (picker_wrap, picker_overlay) = panels::picker(ctx);
    let (saved_wrap, saved_overlay) = panels::saved(ctx);

    let pick_slot: AnyElement = if info.picking {
        picking_spinner(ctx.cx)
    } else {
        picker_wrap
    };

    let title_bar = drag_region("host-titlebar", ctx.window, ctx.cx)
        .flex()
        .items_center()
        .gap_1()
        .flex_none()
        .h(titlebar_h)
        .bg(bg)
        .pl(px(leading_inset(ctx.cx)))
        .child(menu_wrap)
        .child(tab_strip(info, tab_bar, tab_scroll, bg))
        .child(pick_slot)
        .child(tab_overflow)
        .child(saved_wrap)
        .child(theme_button(&controller, info))
        .child(div().flex_none().w(px(CONTROLS_RESERVE_W)))
        .child(
            div()
                .flex_none()
                .occlude()
                .child(window_controls(&controller)),
        );

    let tab_menu_overlay = panels::tab_menu(ctx);

    TitleBar {
        element: title_bar.into_any_element(),
        app_overlay,
        chevron_overlay,
        picker_overlay,
        saved_overlay,
        tab_menu_overlay,
    }
}

/// Config chords read `ctrl+shift+tab`; the key labels take `ctrl-shift-tab`.
fn chord(source: &str) -> String {
    source.replace('+', "-")
}

/// The select-tab chord takes any digit, so it is labeled with `*`.
fn chord_any_digit(source: &str) -> String {
    chord(source).replace(|c: char| c.is_ascii_digit(), "*")
}

fn update_state(state: &UpdateState) -> (IconName, bool, bool) {
    match state {
        UpdateState::Checking => (IconName::RefreshCw, true, false),
        UpdateState::Available(_) => (IconName::ExternalLink, false, true),
        UpdateState::UpToDate => (IconName::CircleCheck, true, false),
        UpdateState::Idle => (IconName::RefreshCw, false, false),
        UpdateState::Failed => (IconName::TriangleAlert, false, false),
    }
}

pub(super) struct AppRow {
    label: String,
    icon: Option<IconName>,
    checked: Option<bool>,
    pub cmd: Option<Cmd>,
}

fn action(label: impl Into<String>, icon: Option<IconName>, cmd: Cmd) -> AppRow {
    AppRow {
        label: label.into(),
        icon,
        checked: None,
        cmd: Some(cmd),
    }
}
fn check(label: &str, checked: bool, cmd: Cmd) -> AppRow {
    AppRow {
        label: label.into(),
        icon: None,
        checked: Some(checked),
        cmd: Some(cmd),
    }
}
fn note(label: impl Into<String>) -> AppRow {
    AppRow {
        label: label.into(),
        icon: None,
        checked: None,
        cmd: None,
    }
}

pub(super) fn app_rows(info: &HostInfo) -> Vec<AppRow> {
    let (update_icon, update_disabled, update_available) = update_state(&info.update);
    let mut update = action(
        info.update_label.to_string(),
        Some(update_icon),
        if update_available {
            Cmd::BannerAction(BannerAction::OpenReleasePage)
        } else {
            Cmd::CheckForUpdates { force: true }
        },
    );
    if update_disabled {
        update.cmd = None;
    }
    vec![
        action("Pick a window...", Some(IconName::Plus), Cmd::BeginPick),
        action(
            "Refresh window list",
            Some(IconName::RefreshCw),
            Cmd::Refresh,
        ),
        check(
            "Show window icons",
            info.icons_in_tabs,
            Cmd::ToggleIconsInTabs,
        ),
        check("Show count badge", info.show_tab_badge, Cmd::ToggleTabBadge),
        check(
            "Show hover preview",
            info.hover_preview_enabled,
            Cmd::ToggleHoverPreview,
        ),
        check(
            "Restore tabs on launch",
            info.restore_session,
            Cmd::ToggleRestoreSession,
        ),
        check("Hide tab bar", !info.show_tab_bar, Cmd::ToggleTabBar),
        note(format!("Next tab: {}", chord(&info.keybinds.next_tab))),
        note(format!("Previous tab: {}", chord(&info.keybinds.prev_tab))),
        note(format!(
            "Go to tab: {}",
            chord_any_digit(&info.keybinds.select_tab)
        )),
        note(format!("Close tab: {}", chord(&info.keybinds.close_tab))),
        note("Pick a window: tab · Close menu: esc"),
        action(
            "Change keyboard shortcuts...",
            Some(IconName::Keyboard),
            Cmd::OpenKeybinds,
        ),
        action(
            "Reload settings",
            Some(IconName::RefreshCw),
            Cmd::ReloadSettings,
        ),
        update,
        check(
            "Beta update channel",
            info.beta_channel,
            Cmd::ToggleUpdateChannel,
        ),
        action(
            "Open GitHub repository",
            Some(IconName::ExternalLink),
            Cmd::OpenRepository,
        ),
        action(
            "Open Slate folder",
            Some(IconName::FolderOpen),
            Cmd::OpenSlateFolder,
        ),
        action(
            "Copy diagnostics",
            Some(IconName::Copy),
            Cmd::CopyDiagnostics,
        ),
        note(info.version_label.to_string()),
        action("Quit Slate", None, Cmd::Shutdown),
    ]
}

pub(super) fn run_app_action(controller: &Entity<Controller>, cmd: Cmd, cx: &mut App) {
    let quit = matches!(cmd, Cmd::Shutdown);
    controller.update(cx, |c, cx| {
        c.dispatch(Cmd::SetOverlay(false), cx);
        c.dispatch(cmd, cx);
    });
    if quit {
        cx.quit();
    }
}

pub(super) fn app_panel(
    info: &HostInfo,
    controller: &Entity<Controller>,
    selected: Option<usize>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let colors = &theme.colors;
    menu_panel(MENU_W, cx).children(app_rows(info).into_iter().enumerate().map(|(index, row)| {
        let enabled = row.cmd.is_some();
        let icon = row
            .icon
            .or_else(|| row.checked.filter(|v| *v).map(|_| IconName::Check));
        let ctrl = controller.clone();
        div()
            .id(("app-menu-row", index))
            .role(Role::MenuItem)
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(theme.radius(Radius::Sm))
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(if enabled { colors.fg } else { colors.fg_subtle })
            .child(div().w(px(16.0)).h(px(16.0)).when_some(icon, |el, icon| {
                el.child(Icon::new(icon).size(IconSize::Sm))
            }))
            .child(row.label)
            .when(enabled, |el| {
                el.cursor_pointer().hover(|style| style.bg(colors.hover))
            })
            .when(selected == Some(index), |el| el.bg(colors.hover))
            .when_some(row.cmd, |el, cmd| {
                el.on_click(move |_, _, cx| run_app_action(&ctrl, cmd.clone(), cx))
            })
    }))
}

fn menu_trigger(ctx: &mut HostCtx) -> (AnyElement, Option<PopupSpec>) {
    let info = ctx.info;
    let controller = ctx.controller.clone();
    let success = ctx.palette.success;
    let (_, _, update_available) = update_state(&info.update);
    let anchor = ctx
        .window
        .use_keyed_state("host-app-menu-anchor", ctx.cx, |_, _| Bounds::default());
    let ctrl = controller.clone();
    let button = IconButton::new(
        "host-menu",
        if info.overlay {
            IconName::X
        } else {
            IconName::Menu
        },
    )
    .tooltip("Slate menu")
    .on_click(move |_, _, cx| {
        ctrl.update(cx, |c, cx| c.dispatch(Cmd::ToggleOverlay, cx));
    });
    let trigger = div()
        .id("menu-overlay-wrap")
        .relative()
        .flex_none()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
        .child(anchor_probe(anchor.clone()))
        .when(update_available, |wrap| {
            wrap.child(
                div()
                    .absolute()
                    .top(px(UPDATE_DOT_INSET))
                    .right(px(UPDATE_DOT_INSET))
                    .size(px(UPDATE_DOT_SIZE))
                    .rounded_full()
                    .bg(success),
            )
        });
    let spec = info.overlay.then(|| {
        PopupSpec::menu(
            PopupKind::App,
            anchor.read(ctx.cx).bottom_left(),
            MENU_W,
            menu_height(app_rows(info).len()),
        )
    });
    (trigger.into_any_element(), spec)
}

fn theme_button(controller: &Entity<Controller>, info: &HostInfo) -> impl IntoElement {
    let (icon, label) = match info.theme.as_ref() {
        "dark" => (IconName::Moon, "Dark theme"),
        "light" => (IconName::Sun, "Light theme"),
        _ => (IconName::Monitor, "System theme"),
    };
    let ctrl = controller.clone();
    div()
        .flex_none()
        .occlude()
        .child(IconButton::new("host-theme", icon).tooltip(label).on_click(
            move |_event, _window, cx| {
                ctrl.update(cx, |c, cx| c.dispatch(Cmd::ToggleTheme, cx));
            },
        ))
}

fn window_controls(controller: &Entity<Controller>) -> WindowControls {
    WindowControls::new("host-controls").on_close({
        let ctrl = controller.clone();
        move |window, cx| {
            ctrl.update(cx, |c, cx| c.dispatch(Cmd::Shutdown, cx));
            window.remove_window();
        }
    })
}

fn leading_inset(cx: &App) -> f32 {
    let theme = cx.theme();
    let rem = theme.base_rem();
    let bar = theme.titlebar_height().to_pixels(rem).as_f32();
    let icon = theme
        .control_height(ControlSize::Md)
        .to_pixels(rem)
        .as_f32();
    inset_from(bar, icon)
}

/// Centers a control in the bar height, never going negative on a short bar.
fn inset_from(bar: f32, icon: f32) -> f32 {
    ((bar - icon) / 2.0).max(0.0)
}

fn picking_spinner(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (spinner_color, side) = (
        theme.colors.fg_muted,
        theme.control_height(ControlSize::default()),
    );
    div()
        .flex_none()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .size(side)
        .child(
            motion::Spinner::new(("host-picking", 0usize))
                .style(motion::SpinnerStyle::Ring)
                .size(IconSize::Md)
                .color(spinner_color),
        )
        .into_any_element()
}

/// A soft edge over the scrolling strip; `solid_left` picks which end keeps the background.
fn fade(bg: gpui::Hsla, solid_left: bool) -> Div {
    let clear = bg.opacity(0.0);
    let (near, far) = if solid_left { (bg, clear) } else { (clear, bg) };
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .when(solid_left, |edge| edge.left_0())
        .when(!solid_left, |edge| edge.right_0())
        .w(px(FADE_W))
        .bg(linear_gradient(
            90.0,
            linear_color_stop(near, 0.0),
            linear_color_stop(far, 1.0),
        ))
}

fn tab_strip(
    info: &HostInfo,
    tab_bar: SlateTabBar,
    tab_scroll: &ScrollHandle,
    bg: gpui::Hsla,
) -> Div {
    let handle = tab_scroll.clone();
    let (offset, max) = (handle.offset().x, handle.max_offset().x);
    let overflowing = max > gpui::Pixels::ZERO;
    let left_fade = fade(bg, true);
    let right_fade = fade(bg, false);
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .when(info.show_tab_bar, |wrap| {
            wrap.child(
                div()
                    .id("host-tabs-scroll")
                    .size_full()
                    .flex()
                    .items_center()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&handle)
                    .child(tab_bar),
            )
            .child({
                let wheel = handle.clone();
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _cx| {
                        let view = window.current_view();
                        let wheel = wheel.clone();
                        window.on_mouse_event(
                            move |event: &ScrollWheelEvent, _phase, window, cx| {
                                if !bounds.contains(&event.position) {
                                    return;
                                }
                                let delta = event.delta.pixel_delta(window.line_height());
                                if delta.x != gpui::Pixels::ZERO {
                                    return;
                                }
                                let max = wheel.max_offset().x;
                                if delta.y == gpui::Pixels::ZERO || max <= gpui::Pixels::ZERO {
                                    return;
                                }
                                let mut offset = wheel.offset();
                                let next = (offset.x + delta.y).clamp(-max, gpui::Pixels::ZERO);
                                if next != offset.x {
                                    offset.x = next;
                                    wheel.set_offset(offset);
                                    cx.notify(view);
                                }
                            },
                        );
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            })
            .when(overflowing && offset < gpui::Pixels::ZERO, |wrap| {
                wrap.child(left_fade)
            })
            .when(overflowing && offset > -max, |wrap| wrap.child(right_fade))
        })
}

#[cfg(test)]
mod tests {
    use super::{chord, chord_any_digit, inset_from, update_state};
    use crate::core::update::UpdateState;
    use ely_gpui_component::primitives::{Icon, IconName};

    #[test]
    fn chords_lose_their_plus_signs() {
        assert_eq!(chord("ctrl+shift+tab"), "ctrl-shift-tab");
        assert_eq!(chord("f5"), "f5");
        assert_eq!(chord(""), "");
    }

    #[test]
    fn a_any_digit_chord_shows_one_star() {
        assert_eq!(chord_any_digit("ctrl+1"), "ctrl-*");
        assert_eq!(chord_any_digit("ctrl+shift+9"), "ctrl-shift-*");
        assert_eq!(chord_any_digit("ctrl+tab"), "ctrl-tab");
    }

    #[test]
    fn every_update_state_has_one_icon_and_one_action() {
        assert_eq!(
            update_state(&UpdateState::Checking),
            (IconName::RefreshCw, true, false),
            "a check in flight spins and cannot be started again"
        );
        assert_eq!(
            update_state(&UpdateState::Available("1.0.0".into())),
            (IconName::ExternalLink, false, true),
            "an available update opens the download page"
        );
        assert_eq!(
            update_state(&UpdateState::UpToDate),
            (IconName::CircleCheck, true, false)
        );
        assert_eq!(
            update_state(&UpdateState::Idle),
            (IconName::RefreshCw, false, false)
        );
        assert_eq!(
            update_state(&UpdateState::Failed),
            (IconName::TriangleAlert, false, false)
        );
    }

    #[test]
    fn an_inset_centers_the_control_and_never_goes_negative() {
        assert_eq!(inset_from(40.0, 24.0), 8.0);
        assert_eq!(inset_from(24.0, 24.0), 0.0);
        assert_eq!(inset_from(16.0, 24.0), 0.0);
    }
}
