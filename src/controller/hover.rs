use gpui::Context;
use std::time::Duration;

use super::dto::{render_snapshot, HoverPreview};
use super::Controller;
use crate::core::TabId;
use crate::timings::{MAX_PREVIEW_DELAY_MS, PREVIEW_LINGER_MS};
use crate::win::capture_window;

impl Controller {
    /// Only in-host modal surfaces need the old member-hiding fallback.
    pub(super) fn overlaying(&self) -> bool {
        crate::core::overlay::blocks_member(
            self.menus.dialog.is_some(),
            self.menus.renaming.is_some(),
            self.menus.saved_prompt.is_some(),
        )
    }

    pub(super) fn menu_overlay(&self) -> bool {
        self.menus.dismissable()
    }

    pub(super) fn preview_hover(
        &mut self,
        tab: TabId,
        anchor: (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) {
        if !self.settings.tabs.hover_preview {
            return;
        }
        self.invalidate_info();
        self.menus.hover_tab = Some(tab);
        self.preview_gen = self.preview_gen.wrapping_add(1);
        if self.menus.hover_preview.is_some() {
            self.show_hover_preview(tab, anchor, cx);
            return;
        }
        let delay = self
            .settings
            .preview_delay_ms
            .clamp(50, MAX_PREVIEW_DELAY_MS);
        self.after_hover_delay(delay, cx, move |c, cx| {
            c.show_hover_preview(tab, anchor, cx);
            c.sync_worker();
            cx.notify();
        });
    }

    pub(super) fn preview_unhover(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if self.menus.hover_tab != Some(tab) {
            return;
        }
        self.invalidate_info();
        self.menus.hover_tab = None;
        self.preview_gen = self.preview_gen.wrapping_add(1);
        if self.menus.hover_preview.is_none() {
            return;
        }
        self.after_hover_delay(PREVIEW_LINGER_MS, cx, |c, cx| {
            if !c.menus.card_hovered {
                c.hide_hover_preview();
                c.sync_worker();
                cx.notify();
            }
        });
    }

    pub(super) fn preview_card_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.invalidate_info();
        self.menus.card_hovered = hovered;
        self.preview_gen = self.preview_gen.wrapping_add(1);
        if hovered || self.menus.hover_preview.is_none() || self.menus.hover_tab.is_some() {
            return;
        }
        self.after_hover_delay(PREVIEW_LINGER_MS, cx, |c, cx| {
            if !c.menus.card_hovered && c.menus.hover_tab.is_none() {
                c.hide_hover_preview();
                c.sync_worker();
                cx.notify();
            }
        });
    }

    pub(super) fn toggle_hover_preview(&mut self) {
        self.invalidate_info();
        self.settings.tabs.hover_preview = !self.settings.tabs.hover_preview;
        if !self.settings.tabs.hover_preview {
            self.menus.hover_tab = None;
            self.menus.card_hovered = false;
            self.preview_gen = self.preview_gen.wrapping_add(1);
            self.hide_hover_preview();
        }
        self.save_settings();
    }

    fn after_hover_delay(
        &mut self,
        ms: u64,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let gen = self.preview_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms))
                .await;
            let _ = this.update(cx, |c, cx| {
                if c.preview_gen == gen {
                    f(c, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn show_hover_preview(
        &mut self,
        tab: TabId,
        anchor: (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) {
        self.invalidate_info();
        let (Some(_host), Some(group)) = (self.host_hwnd, self.active_group) else {
            return;
        };
        let Some(hwnd) = self.hwnd_of_tab(group, tab) else {
            return;
        };
        let active = self.active_hwnd(group);
        let menu_open = self.menu_overlay();
        let cached = self.snapshots.get(&hwnd).cloned();
        self.menus.hover_preview = Some(HoverPreview {
            tab,
            anchor,
            image: cached,
        });
        if Some(hwnd) != active || menu_open {
            return;
        }
        let gen = self.preview_gen;
        cx.spawn(async move |this, cx| {
            let snapshot = cx
                .background_executor()
                .spawn(async move { capture_window(hwnd) })
                .await;
            let _ = this.update(cx, |controller, cx| {
                if controller.preview_gen != gen {
                    return;
                }
                let image = snapshot.and_then(render_snapshot);
                if let Some(image) = image.as_ref() {
                    controller.snapshots.insert(hwnd, image.clone());
                }
                let fallback = controller.snapshots.get(&hwnd).cloned();
                if let Some(preview) = controller.menus.hover_preview.as_mut() {
                    preview.image = image.or(fallback);
                }
                controller.invalidate_info();
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn hide_hover_preview(&mut self) {
        self.invalidate_info();
        self.menus.hover_preview = None;
        self.menus.card_hovered = false;
    }

    pub(super) fn dismiss_hover_preview(&mut self) {
        if self.menus.hover_preview.is_none() {
            return;
        }
        self.menus.hover_tab = None;
        self.menus.card_hovered = false;
        self.preview_gen = self.preview_gen.wrapping_add(1);
        self.hide_hover_preview();
    }
}
