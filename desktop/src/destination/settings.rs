//! The route settings, listed in place of what was found: which holes and gates a way
//! may take.

use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext, Context, Div, FontWeight, IntoElement, KeyDownEvent, ParentElement, Styled, Window,
    div, px,
};

use crate::api::Routing;
use crate::routing::Setting;
use crate::theme::HEADING;
use crate::ui::rpx;

use super::view::{ROW, heading, hint, icon, keycap};
use super::{DestinationDialog, stepped};

/// The route settings listed to be changed.
#[derive(Debug, Default)]
pub(super) struct Panel {
    /// `None` until they are read.
    routing: Option<Routing>,
    row: usize,
    /// Whether anything was changed, and the ways have to be worked out again.
    changed: bool,
}

/// One route setting: what it is, and what it is set to between the arrows that change it.
fn setting_row(
    setting: Setting,
    routing: &Routing,
    (index, selected): (usize, usize),
    theme: &Theme,
) -> Div {
    let chosen = index == selected;
    let muted = theme.muted_foreground;
    let (value, meaning) = setting.value(routing);
    let arrow = |path| {
        icon(
            path,
            11.0,
            if chosen {
                theme.primary
            } else {
                muted.opacity(0.4)
            },
        )
    };
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(rpx(10.0))
        .h(rpx(ROW))
        .px(rpx(14.0))
        .text_size(rpx(13.5))
        .text_color(theme.foreground.opacity(if chosen { 1.0 } else { 0.85 }))
        .when(chosen, |d| {
            d.bg(theme.primary.opacity(0.12)).child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(2.0))
                    .bg(theme.primary),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(setting.label()))
        .child(
            div()
                .flex_none()
                .text_size(rpx(11.5))
                .text_color(muted)
                .child(meaning),
        )
        .child(arrow("icons/arrow-left.svg"))
        .child(
            div()
                .flex_none()
                .w(rpx(120.0))
                .flex()
                .justify_center()
                .font_family(HEADING)
                .font_weight(FontWeight::MEDIUM)
                .child(value),
        )
        .child(arrow("icons/arrow-right.svg"))
}

impl DestinationDialog {
    /// List the route settings in place of what was found, or put them away again.
    pub(super) fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(panel) = self.settings.take() {
            // What was found was found under the old settings.
            if let (true, Some(routing)) = (panel.changed, panel.routing) {
                self.find_home = Arc::new(self.find_home.under(routing));
                self.shortcuts.clear();
                self.forget_route();
                self.find_way_home(window, cx);
            }
            return cx.notify();
        }
        self.settings = Some(Panel::default());
        cx.notify();
        let ways = Arc::clone(&self.find_home);
        cx.spawn(async move |this, cx| {
            let routing = cx.background_spawn(async move { ways.routing() }).await;
            this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.settings {
                    panel.routing = Some(routing);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Move the selected setting one step, and tell the server.
    pub(super) fn nudge(&mut self, step: isize, cx: &mut Context<'_, Self>) {
        let Some(panel) = &mut self.settings else {
            return;
        };
        let Some(routing) = &mut panel.routing else {
            return;
        };
        let Some(setting) = Setting::listed(routing).get(panel.row).copied() else {
            return;
        };
        let Some(change) = setting.nudge(routing, step) else {
            return;
        };
        panel.changed = true;
        cx.notify();
        let (client, Some(map_id)) = (self.client.clone(), self.map_id) else {
            return;
        };
        // Kept here whatever comes of it: the ways go by what is set in front of the user.
        cx.background_spawn(async move { client.save_user_settings(map_id, &change) })
            .detach();
    }

    /// The keys while the settings are listed: they take them all.
    pub(super) fn settings_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        cx.stop_propagation();
        let Some(panel) = &mut self.settings else {
            return;
        };
        let rows = panel
            .routing
            .as_ref()
            .map_or(0, |routing| Setting::listed(routing).len());
        match event.keystroke.key.as_str() {
            "escape" | "enter" => self.toggle_settings(window, cx),
            "," if event.keystroke.modifiers.control => self.toggle_settings(window, cx),
            "down" => panel.row = stepped(panel.row, 1, rows),
            "up" => panel.row = stepped(panel.row, -1, rows),
            _ => return,
        }
        cx.notify();
    }

    /// The route settings, listed in place of what was found.
    pub(super) fn settings_rows(panel: &Panel, theme: &Theme) -> Vec<gpui_kit::AnyElement> {
        let mut rows = vec![heading("Route settings", theme).into_any_element()];
        match &panel.routing {
            Some(routing) => {
                let listed = Setting::listed(routing);
                let lines = listed.into_iter().enumerate().map(|(index, setting)| {
                    setting_row(setting, routing, (index, panel.row), theme).into_any_element()
                });
                rows.extend(lines);
            }
            None => rows.push(
                div()
                    .flex()
                    .items_center()
                    .h(rpx(ROW))
                    .px(rpx(14.0))
                    .text_size(rpx(12.5))
                    .text_color(theme.muted_foreground)
                    .child("Reading them…")
                    .into_any_element(),
            ),
        }
        rows
    }

    pub(super) fn settings_footer(theme: &Theme) -> Div {
        let fg = theme.foreground.opacity(0.8);
        let key = |path| keycap(theme).child(icon(path, 11.0, fg));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(rpx(14.0))
            .h(rpx(32.0))
            .px(rpx(12.0))
            .border_t_1()
            .border_color(theme.foreground.opacity(0.1))
            .bg(theme.foreground.opacity(0.03))
            .child(hint(
                vec![key("icons/arrow-up.svg"), key("icons/arrow-down.svg")],
                "Pick",
                theme,
            ))
            .child(hint(
                vec![key("icons/arrow-left.svg"), key("icons/arrow-right.svg")],
                "Change",
                theme,
            ))
            .child(
                hint(vec![keycap(theme).child("Esc")], "Back", theme)
                    .ml_auto()
                    .flex_none(),
            )
    }
}
