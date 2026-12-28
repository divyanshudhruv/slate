use std::{cell::RefCell, rc::Rc};

use crate::controller::{Cmd, Controller};
use crate::ui::window_hwnd;
use crate::win::host::overlay::{place_popup, popup_rect};
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    div, px, size, App, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};

use super::{
    hover_card,
    overlays::{PopupKind, PopupSpec},
    panels, title_bar,
};

pub(super) type OpenPopup = Rc<RefCell<Option<(PopupKind, WindowHandle<PopupView>)>>>;

pub(super) fn state() -> OpenPopup {
    Rc::new(RefCell::new(None))
}

impl PopupKind {
    fn close(self) -> Cmd {
        match self {
            Self::App => Cmd::SetOverlay(false),
            Self::Tabs => Cmd::SetTabMenu(false),
            Self::Picker => Cmd::SetPickerOpen(false),
            Self::Saved => Cmd::SetSavedMenu(false),
            Self::Context => Cmd::CloseTabMenu,
            Self::Preview => Cmd::DismissPreview,
        }
    }

    fn key(self, key: &str) -> Option<Cmd> {
        let delta = match key {
            "up" => -1,
            "down" => 1,
            _ => 0,
        };
        if key == "escape" {
            return Some(self.close());
        }
        match (self, key, delta) {
            (Self::Tabs, "enter", _) => Some(Cmd::ConfirmTabMenuCursor),
            (Self::Picker, "enter", _) => Some(Cmd::TogglePickerCursor),
            (Self::Saved, "enter", _) => Some(Cmd::ConfirmSavedMenuCursor),
            (Self::Context, "enter", _) => Some(Cmd::ConfirmContextMenuCursor),
            (Self::Tabs, _, -1 | 1) => Some(Cmd::MoveTabMenuCursor { delta }),
            (Self::Picker, _, -1 | 1) => Some(Cmd::MovePickerCursor { delta }),
            (Self::Saved, _, -1 | 1) => Some(Cmd::MoveSavedMenuCursor { delta }),
            (Self::Context, _, -1 | 1) => Some(Cmd::MoveContextMenuCursor { delta }),
            _ => None,
        }
    }
}

pub(super) struct PopupView {
    controller: Entity<Controller>,
    kind: PopupKind,
    rect: (i32, i32, i32, i32),
    focus: FocusHandle,
    dismiss_on_deactivation: bool,
    activated: bool,
    app_cursor: Option<usize>,
    _activation: Subscription,
}

impl PopupView {
    fn new(
        controller: Entity<Controller>,
        kind: PopupKind,
        rect: (i32, i32, i32, i32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.activated = true;
            } else if this.dismiss_on_deactivation && this.activated {
                this.controller
                    .update(cx, |c, cx| c.dispatch(this.kind.close(), cx));
            }
        });
        Self {
            controller,
            kind,
            rect,
            focus,
            dismiss_on_deactivation: kind != PopupKind::Preview,
            activated: false,
            app_cursor: None,
            _activation: activation,
        }
    }
}

impl Render for PopupView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let info = self.controller.read_with(cx, |c, _| c.host_info());
        let ctrl = self.controller.clone();
        let kind = self.kind;
        let content = match kind {
            PopupKind::App => {
                Some(title_bar::app_panel(&info, &ctrl, self.app_cursor, cx).into_any_element())
            }
            PopupKind::Tabs => Some(panels::tabs_panel(&info, &ctrl, cx).into_any_element()),
            PopupKind::Picker => Some(panels::picker_panel(&info, &ctrl, cx).into_any_element()),
            PopupKind::Saved => Some(panels::saved_panel(&info, &ctrl, cx).into_any_element()),
            PopupKind::Context => {
                panels::context_panel(&info, &ctrl, cx).map(|p| p.into_any_element())
            }
            PopupKind::Preview => info.hover_preview.as_ref().map(|preview| {
                let tab = info.tabs.iter().find(|t| t.id == preview.tab);
                let ctrl = ctrl.clone();
                hover_card::hover_card(cx, preview, tab, move |hovered, _, cx| {
                    let hovered = *hovered;
                    ctrl.update(cx, |c, cx| c.dispatch(Cmd::PreviewCardHover(hovered), cx));
                })
            }),
        };
        if kind != PopupKind::Preview && window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        div()
            .id("native-overlay")
            .size_full()
            .overflow_y_scroll()
            .bg(cx.theme().colors.overlay)
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                let key = event.keystroke.key.as_str();
                if kind == PopupKind::App && matches!(key, "up" | "down" | "enter") {
                    let info = ctrl.read_with(cx, |c, _| c.host_info());
                    let rows = title_bar::app_rows(&info);
                    if key == "enter" {
                        if let Some(cmd) = this
                            .app_cursor
                            .and_then(|i| rows.get(i))
                            .and_then(|row| row.cmd.clone())
                        {
                            title_bar::run_app_action(&ctrl, cmd, cx);
                        }
                    } else {
                        let delta = if key == "up" { -1 } else { 1 };
                        let enabled = rows
                            .iter()
                            .enumerate()
                            .filter_map(|(i, row)| row.cmd.is_some().then_some(i))
                            .collect::<Vec<_>>();
                        this.app_cursor =
                            crate::core::step_cursor(this.app_cursor, &enabled, delta);
                        cx.notify();
                    }
                    cx.stop_propagation();
                } else if let Some(cmd) = kind.key(key) {
                    cx.stop_propagation();
                    ctrl.update(cx, |c, cx| c.dispatch(cmd, cx));
                }
            }))
            .children(content)
    }
}

/// Reconcile the owned popup after the host frame, when opening/updating another window is safe.
pub(super) fn sync(
    state: OpenPopup,
    host: isize,
    controller: Entity<Controller>,
    spec: Option<PopupSpec>,
    cx: &mut App,
) {
    let desired = spec.and_then(|spec| {
        popup_rect(host, spec.anchor, (spec.width, spec.height)).map(|rect| (spec, rect))
    });
    let mut state = state.borrow_mut();
    if let Some((kind, handle)) = *state {
        if desired.as_ref().is_some_and(|(s, _)| s.kind == kind) {
            let (_, rect) = desired.unwrap();
            if handle
                .update(cx, |view, window, cx| {
                    if view.rect != rect {
                        if !window_hwnd(window).is_some_and(|hwnd| {
                            place_popup(hwnd, host, rect, kind == PopupKind::Preview, false)
                        }) {
                            return false;
                        }
                        view.rect = rect;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            {
                return;
            }
        }
        let _ = handle.update(cx, |view, window, _| {
            view.dismiss_on_deactivation = false;
            window.remove_window();
        });
        *state = None;
    }
    let Some((spec, rect)) = desired else {
        return;
    };
    let kind = spec.kind;
    let controller_for_window = controller.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            gpui::point(px(0.0), px(0.0)),
            size(px(spec.width), px(spec.height)),
        ))),
        kind: WindowKind::PopUp,
        titlebar: None,
        show: false,
        focus: false,
        is_resizable: false,
        is_movable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    if let Ok(handle) = cx.open_window(options, move |window, cx| {
        cx.new(|cx| PopupView::new(controller_for_window, kind, rect, window, cx))
    }) {
        let placed = handle
            .update(cx, |view, window, _| {
                let ok = window_hwnd(window).is_some_and(|hwnd| {
                    place_popup(hwnd, host, rect, kind == PopupKind::Preview, true)
                });
                if !ok {
                    view.dismiss_on_deactivation = false;
                    window.remove_window();
                } else if kind != PopupKind::Preview {
                    window.activate_window();
                }
                ok
            })
            .unwrap_or(false);
        if placed {
            *state = Some((kind, handle));
            return;
        }
    }
    controller.update(cx, |c, cx| c.dispatch(kind.close(), cx));
}
