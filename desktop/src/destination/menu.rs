//! All there is to do with one row, listed in its place with Shift+Enter: the ways to fly
//! there, and its pages on the websites.

use gpui_kit::component::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext, Context, Div, ImageFormat, IntoElement, KeyDownEvent, ParentElement, Styled,
    Window, div, img,
};

use crate::killboard::{self, Around};
use crate::ui::rpx;

use super::target::{Picked, Target};
use super::view::{Pictures, ROW, heading, hint, icon, keycap};
use super::{DestinationDialog, WRECK_ICON, stepped};

/// A website a row can be looked up on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Site {
    Zkill,
    Dotlan,
    Anoik,
}

impl Site {
    fn name(self) -> &'static str {
        match self {
            Site::Zkill => "zKillboard",
            Site::Dotlan => "Dotlan",
            Site::Anoik => "Anoik.is",
        }
    }

    /// Its icon, which says where a row of the menu leads. Dotlan's is a bitmap, whatever
    /// it is called.
    fn icon(self) -> (&'static str, ImageFormat) {
        match self {
            Site::Zkill => (WRECK_ICON, ImageFormat::Png),
            Site::Dotlan => ("https://evemaps.dotlan.net/favicon.ico", ImageFormat::Bmp),
            Site::Anoik => ("https://anoik.is/static/favicon.png", ImageFormat::Png),
        }
    }
}

/// One thing that can be done with a row, as Shift+Enter lists them.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Act {
    /// Fly there.
    Go(Picked),
    /// A page on a website, by what it is of and where it is.
    Page(Site, String, String),
    /// zKillboard for what the system is part of, which EVE is asked for first.
    Around(Around, i64),
}

impl Act {
    fn site(&self) -> Option<Site> {
        match self {
            Act::Go(_) => None,
            Act::Page(site, ..) => Some(*site),
            Act::Around(..) => Some(Site::Zkill),
        }
    }

    pub(super) fn label(&self) -> String {
        match self {
            Act::Go(Picked::One) => "Set destination".into(),
            Act::Go(Picked::Waypoint) => "Add waypoint".into(),
            Act::Go(Picked::Everyone) => "Set destination for everyone online".into(),
            Act::Go(Picked::Direct) => "Set destination by gate only".into(),
            Act::Page(site, of, _) => format!("{}  ·  {of}", site.name()),
            Act::Around(Around::Constellation, _) => "zKillboard  ·  Constellation".into(),
            Act::Around(Around::Region, _) => "zKillboard  ·  Region".into(),
        }
    }

    /// All there is to do with `target`: to fly there, then what the websites have on it
    /// and on where it is, as the map on the website offers them.
    pub(super) fn listed(target: &Target) -> Vec<Act> {
        let go = [
            Picked::One,
            Picked::Waypoint,
            Picked::Everyone,
            Picked::Direct,
        ];
        let mut acts: Vec<Act> = go.into_iter().map(Act::Go).collect();
        let zkill = |of: &str, path: String| {
            let url = format!("https://zkillboard.com/{path}/");
            Act::Page(Site::Zkill, of.into(), url)
        };
        match target {
            Target::Pilot(pilot) => {
                acts.push(zkill(
                    &pilot.name,
                    format!("character/{}", pilot.character_id),
                ));
            }
            Target::Station(station) => {
                acts.push(zkill("Station", format!("location/{}", station.id)));
            }
            _ => {}
        }
        let Some(place) = target.place() else {
            return acts;
        };
        acts.push(zkill("System", format!("system/{}", place.id)));
        acts.push(Act::Around(Around::Constellation, place.id));
        acts.push(Act::Around(Around::Region, place.id));
        // Dotlan goes by name, with a line for every space.
        let dotlan = |of: &str, path: String| {
            let url = format!("https://evemaps.dotlan.net/{}", path.replace(' ', "_"));
            Act::Page(Site::Dotlan, of.into(), url)
        };
        acts.push(dotlan("System", format!("system/{}", place.name)));
        if let Some(region) = &place.region {
            acts.push(dotlan("Region map", format!("map/{region}/{}", place.name)));
        }
        if place.wormhole {
            let url = format!("https://anoik.is/systems/{}", place.name);
            acts.push(Act::Page(Site::Anoik, "System".into(), url));
        } else {
            // How far a capital jumps from here.
            let range = format!("range/Revelation,5/{}", place.name);
            acts.push(dotlan("Jump range", range));
        }
        acts
    }
}

/// What can be done with the row Shift+Enter was pressed on, listed in place of the rest.
pub(super) struct Menu {
    target: Target,
    pub(super) acts: Vec<Act>,
    row: usize,
}

impl DestinationDialog {
    /// List what can be done with the row that is selected.
    pub(super) fn open_menu(&mut self, cx: &mut Context<'_, Self>) {
        let Some(target) = self.hit().and_then(|at| self.hits.get(at)).cloned() else {
            return;
        };
        let acts = Act::listed(&target);
        let icons = acts.iter().filter_map(Act::site).map(Site::icon);
        let icons = icons
            .map(|(url, format)| (url.to_string(), format))
            .collect();
        self.fetch(icons, cx);
        self.menu = Some(Menu {
            target,
            acts,
            row: 0,
        });
        cx.notify();
    }

    /// The keys while a row's menu is listed: they take them all.
    pub(super) fn menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        cx.stop_propagation();
        let Some(menu) = &mut self.menu else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" | "left" | "backspace" => self.menu = None,
            "down" | "tab" => menu.row = stepped(menu.row, 1, menu.acts.len()),
            "up" => menu.row = stepped(menu.row, -1, menu.acts.len()),
            "enter" => return self.act(window, cx),
            _ => return,
        }
        cx.notify();
    }

    /// Do what is selected in the menu.
    fn act(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(menu) = &self.menu else {
            return;
        };
        match menu.acts.get(menu.row).cloned() {
            Some(Act::Go(picked)) => {
                let target = menu.target.clone();
                self.take(target, picked, cx);
                window.remove_window();
            }
            Some(Act::Page(_, _, url)) => {
                cx.open_url(&url);
                self.close(None, window, cx);
            }
            Some(Act::Around(around, system)) => {
                self.searching = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let url = cx
                        .background_spawn(async move { killboard::around(system, around) })
                        .await;
                    this.update(cx, |this, cx| {
                        this.searching = false;
                        // Without an answer the menu stays, to pick something else.
                        if let Some(url) = url {
                            cx.open_url(&url);
                            this.finish(None, cx);
                            this.dismiss = true;
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            None => {}
        }
    }

    /// What can be done with a row, listed in place of what was found.
    pub(super) fn menu_rows(
        menu: &Menu,
        pictures: &Pictures,
        theme: &Theme,
    ) -> Vec<gpui_kit::AnyElement> {
        let mut rows = vec![heading(menu.target.name(), theme).into_any_element()];
        rows.extend(menu.acts.iter().enumerate().map(|(index, act)| {
            let chosen = index == menu.row;
            // The key that does the same from the search, without coming here.
            let held = match act {
                Act::Go(Picked::Waypoint) => Some("Ctrl"),
                Act::Go(Picked::Direct) => Some("Alt"),
                _ => None,
            };
            // A line wherever it goes on to another website.
            let first_page = index > 0 && act.site() != menu.acts[index - 1].site();
            // In front, where it leads: the website's own icon, or out into space.
            let site = act.site().map(|site| site.icon().0);
            let lead = match site.map(|url| pictures.get(url).cloned().flatten()) {
                Some(Some(picture)) => img(picture).flex_none().size(rpx(16.0)).into_any_element(),
                Some(None) => div().flex_none().size(rpx(16.0)).into_any_element(),
                None => icon("icons/rocket.svg", 16.0, theme.muted_foreground).into_any_element(),
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(rpx(10.0))
                .h(rpx(ROW))
                .px(rpx(14.0))
                .text_size(rpx(13.5))
                .text_color(theme.foreground.opacity(if chosen { 1.0 } else { 0.85 }))
                .when(first_page, |d| {
                    d.border_t_1().border_color(theme.foreground.opacity(0.08))
                })
                .when(chosen, |d| d.bg(theme.primary.opacity(0.12)))
                .child(lead)
                .child(div().flex_1().truncate().child(act.label()))
                .children(held.map(|held| {
                    let fg = theme.foreground.opacity(0.8);
                    let enter = keycap(theme).child(icon("icons/corner-down-left.svg", 11.0, fg));
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(rpx(4.0))
                        .child(keycap(theme).child(held))
                        .child(enter)
                }))
                .when(chosen && held.is_none(), |d| {
                    d.child(icon("icons/corner-down-left.svg", 12.0, theme.primary))
                })
                .into_any_element()
        }));
        rows
    }

    pub(super) fn menu_footer(theme: &Theme) -> Div {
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
                vec![key("icons/corner-down-left.svg")],
                "Do it",
                theme,
            ))
            .child(
                hint(vec![keycap(theme).child("Esc")], "Back", theme)
                    .ml_auto()
                    .flex_none(),
            )
    }
}
