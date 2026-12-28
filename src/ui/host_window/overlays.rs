use ely_gpui_component::theme::{ActiveTheme, Elevation, Radius};
use gpui::{
    canvas, div, px, App, Bounds, Div, Entity, IntoElement, ParentElement, Pixels, Point, Styled,
};

pub(super) use crate::ui::metrics::{MENU_W, MENU_W_SAVED, MENU_W_TAB_MENU};
use crate::ui::metrics::{PANEL_PAD, ROW_H};

pub(super) fn menu_panel(width: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .p_1()
        .w(px(width))
        .rounded(theme.radius(Radius::Lg))
        .bg(theme.colors.overlay)
        .border_1()
        .border_color(theme.colors.border)
        .shadow(theme.elevation(Elevation::Floating))
}

pub(super) fn menu_height(rows: usize) -> f32 {
    rows as f32 * ROW_H + PANEL_PAD
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PopupKind {
    App,
    Tabs,
    Picker,
    Saved,
    Context,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PopupSpec {
    pub kind: PopupKind,
    pub anchor: (f32, f32),
    pub width: f32,
    pub height: f32,
}
impl PopupSpec {
    pub fn menu(kind: PopupKind, at: Point<Pixels>, width: f32, height: f32) -> Self {
        Self {
            kind,
            anchor: (at.x.as_f32(), at.y.as_f32()),
            width,
            height,
        }
    }
    pub fn preview(anchor: (f32, f32, f32, f32)) -> Self {
        use crate::ui::metrics::{CARD_GAP, CARD_H, CARD_W};
        Self {
            kind: PopupKind::Preview,
            anchor: (anchor.0, anchor.1 + anchor.3 + CARD_GAP),
            width: CARD_W,
            height: CARD_H,
        }
    }
}

/// Tracks the trigger's bounds so its overlay can open against it; a move asks for one repaint.
pub(super) fn anchor_probe(anchor: Entity<Bounds<Pixels>>) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let changed = anchor.update(cx, |tracked, _| {
                std::mem::replace(tracked, bounds) != bounds
            });
            if changed {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_height_grows_a_row_at_a_time() {
        assert_eq!(menu_height(0), PANEL_PAD);
        assert_eq!(menu_height(1), ROW_H + PANEL_PAD);
        assert_eq!(menu_height(9), 9.0 * ROW_H + PANEL_PAD);
    }
}
