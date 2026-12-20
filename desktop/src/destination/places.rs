//! The search for somewhere to fly to: systems, stations and pilots, the way home, the
//! ways through the map's holes, and what a choice does to the route.

use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};

use crate::home::{Shortcut, WayHome};
use crate::ui::rpx;

use super::board::Then;
use super::target::{
    Choice, Found, NEAR, Picked, Route, Target, asks_home, by_alias, listed, pilots_named,
};
use super::view::{STEP, steps};
use super::{DestinationDialog, Lines, Pilot, ROUTE_LINES, SETTLE, Spelled, Whole, stepped};

impl DestinationDialog {
    /// Ask the map who is online and where. Someone who may not see that has no pilots to
    /// pick, and the rest of the search is as it was.
    pub(super) fn read_pilots(
        &mut self,
        map_id: i64,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let client = self.client.clone();
        cx.spawn_in(window, async move |this, cx| {
            let pilots = cx
                .background_spawn(async move { client.pilots(map_id) })
                .await
                .unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                this.on_map = pilots;
                // A name may be typed already.
                this.search(window, cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn pilot(&self) -> Option<&Pilot> {
        self.pilots.get(self.current)
    }

    /// Work out the way home for the character the dialog is on, which reads the map.
    pub(super) fn find_way_home(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.home_asked += 1;
        let asked = self.home_asked;
        self.home = None;
        let find = Arc::clone(&self.find_home);
        let pilot = self.pilot().map(|pilot| pilot.name.clone());
        cx.spawn_in(window, async move |this, cx| {
            let home = cx
                .background_spawn(async move { find.home(pilot.as_deref()) })
                .await;
            this.update_in(cx, |this, window, cx| {
                if this.home_asked != asked {
                    return;
                }
                this.home = Some(home);
                // "home" may be typed already, and waiting on this.
                this.search(window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Tab: the next character, or the one before. Home is somewhere else for each.
    pub(super) fn cycle(&mut self, step: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.pilots.len() < 2 {
            return;
        }
        self.current = stepped(self.current, step, self.pilots.len());
        self.find_way_home(window, cx);
        self.search(window, cx);
    }

    /// Ask the server for places called `query`, once the typing rests.
    pub(super) fn search_places(&mut self, query: &str, cx: &mut Context<'_, Self>) {
        self.asked += 1;
        self.waiting = None;
        let asked = self.asked;
        let query = query.to_string();
        // The way home needs no answer from the server, so it is there at once.
        let home = match &self.home {
            Some(WayHome::Fly(entrance)) if asks_home(&query) => {
                Some(Target::Home(entrance.clone()))
            }
            _ => None,
        };
        // One letter is enough for an alias, which is often one digit, and for nothing else.
        let short = query.chars().count() < 2;
        if query.is_empty() {
            self.hits = home.into_iter().collect();
            self.selected = 0;
            self.searching = false;
            cx.notify();
            return;
        }
        // What is listed stays until the answer is in, so the list does not blink with every
        // letter. Only the way home comes and goes at once: it needs no answer.
        let had_home = matches!(self.hits.first(), Some(Target::Home(_)));
        if home.is_some() != had_home {
            let rest = self
                .hits
                .drain(..)
                .filter(|hit| !matches!(hit, Target::Home(_)));
            self.hits = home.iter().cloned().chain(rest).collect();
            self.selected = 0;
        }
        self.searching = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            if this
                .read_with(cx, |this, _| this.asked != asked)
                .unwrap_or(true)
            {
                return;
            }
            let Ok((ways, flying, pilots)) = this.read_with(cx, |this, _| {
                let flying = this.pilot().map(|pilot| pilot.name.clone());
                let pilots = if short {
                    Vec::new()
                } else {
                    pilots_named(&this.on_map, &query, flying.as_deref())
                };
                (Arc::clone(&this.find_home), flying, pilots)
            }) else {
                return;
            };
            let (hits, shortcuts) = cx
                .background_spawn({
                    let query = query.clone();
                    async move {
                        let hits = if short {
                            listed(Found {
                                mapped: by_alias(ways.called(&query, flying.as_deref()), &query),
                                ..Found::default()
                            })
                        } else {
                            listed(Found {
                                systems: client.search_systems(&query).unwrap_or_default(),
                                mapped: ways.called(&query, flying.as_deref()),
                                near: ways.nearest(&query, flying.as_deref(), NEAR),
                                pilots,
                                // A server from before stations could be searched finds
                                // systems only.
                                stations: client.search_stations(&query).unwrap_or_default(),
                            })
                        };
                        let systems: Vec<i64> = hits.iter().filter_map(Target::system_id).collect();
                        let shortcuts = ways.shortcuts(&systems, flying.as_deref());
                        (hits, shortcuts)
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if this.asked != asked {
                    return;
                }
                this.searching = false;
                this.hits = home.into_iter().chain(hits).collect();
                this.shortcuts = shortcuts;
                this.forget_route();
                this.fetch_pictures(cx);
                this.selected = 0;
                cx.notify();
                // Enter was pressed before the answer was in: it meant this list.
                this.pick_waiting(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Enter was pressed before there was anything listed: take the first row now there is.
    fn pick_waiting(&mut self, cx: &mut Context<'_, Self>) {
        if self.hits.is_empty() {
            return;
        }
        if let Some(picked) = self.waiting.take() {
            let target = self.hits[0].clone();
            self.take(target, picked, cx);
            self.dismiss = true;
        }
    }

    /// The way through the map's holes to the row at `index`, where there is one.
    pub(super) fn shortcut(&self, index: usize) -> Option<&Shortcut> {
        let id = self.hits.get(index)?.system_id()?;
        self.shortcuts.get(&id)
    }

    fn choice(&self, target: Target, picked: Picked) -> Choice {
        // A shortcut is this pilot's: everyone online is not where they are.
        let stops = match picked {
            Picked::Everyone | Picked::Direct => None,
            Picked::One | Picked::Waypoint => target
                .system_id()
                .and_then(|id| self.shortcuts.get(&id))
                .map(|shortcut| shortcut.stops.clone()),
        };
        Choice {
            target,
            stops: stops.unwrap_or_default(),
            route: match picked {
                Picked::Waypoint => Route::Add,
                Picked::One | Picked::Everyone | Picked::Direct => Route::Replace,
            },
            pilot: match picked {
                Picked::Everyone => None,
                Picked::One | Picked::Waypoint | Picked::Direct => {
                    self.pilot().map(|pilot| pilot.name.clone())
                }
            },
        }
    }

    pub(super) fn choose(
        &mut self,
        index: usize,
        picked: Picked,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        // The commands come before what was found.
        let words = self.suggested.len();
        if self.board.is_some() || index < words {
            self.selected = index;
            return self.enter(Then::TypeOn, window, cx);
        }
        let Some(target) = self.hits.get(index - words).cloned() else {
            return;
        };
        self.take(target, picked, cx);
        window.remove_window();
    }

    /// Fly to what was picked.
    pub(super) fn take(&mut self, target: Target, picked: Picked, cx: &mut Context<'_, Self>) {
        let choice = self.choice(target, picked);
        self.finish(Some(choice), cx);
    }

    /// Right spells out the way to the selected row, left puts it away. They are caught
    /// as the input's own actions, before it moves in what is typed; where there is no way
    /// to show or to put away, they are left to it.
    pub(super) fn spell_out(&mut self, cx: &mut Context<'_, Self>) {
        if self.settings.is_some() {
            cx.stop_propagation();
            return self.nudge(1, cx);
        }
        let hit = self.hit();
        let stops = hit.is_some_and(|at| self.shortcut(at).is_some());
        let to = hit
            .and_then(|at| self.hits.get(at))
            .and_then(Target::ends_in);
        let next = match (self.expanded, to) {
            (Spelled::No, _) if stops => Spelled::Stops,
            (Spelled::No | Spelled::Stops, Some(_)) => Spelled::Full,
            _ => return,
        };
        cx.stop_propagation();
        self.expanded = next;
        if let (Spelled::Full, Some(to)) = (next, to) {
            self.find_route(to, cx);
        }
        cx.notify();
    }

    pub(super) fn put_away(&mut self, cx: &mut Context<'_, Self>) {
        if self.settings.is_some() {
            cx.stop_propagation();
            return self.nudge(-1, cx);
        }
        let stops = self.hit().is_some_and(|at| self.shortcut(at).is_some());
        let back = match self.expanded {
            Spelled::No => return,
            Spelled::Full if stops => Spelled::Stops,
            Spelled::Full | Spelled::Stops => Spelled::No,
        };
        cx.stop_propagation();
        self.expanded = back;
        cx.notify();
    }

    /// What is listed changed, or how routes are worked out: the whole way shown was for
    /// what was there before.
    pub(super) fn forget_route(&mut self) {
        self.route = None;
        if self.expanded == Spelled::Full {
            self.expanded = Spelled::Stops;
        }
    }

    /// Work out the whole way to the system `to`, unless it is the one already asked for.
    fn find_route(&mut self, to: i64, cx: &mut Context<'_, Self>) {
        if self.route.as_ref().is_some_and(|(known, _)| *known == to) {
            return;
        }
        self.route = Some((to, Whole::Asked));
        self.route_scroll.set_offset(point(px(0.0), px(0.0)));
        let ways = Arc::clone(&self.find_home);
        let pilot = self.pilot().map(|pilot| pilot.name.clone());
        cx.spawn(async move |this, cx| {
            let legs = cx
                .background_spawn(async move { ways.route(to, pilot.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                if let Some((asked, found)) = &mut this.route
                    && *asked == to
                {
                    *found = legs.map_or(Whole::None, Whole::Found);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Scroll the whole way by one line, when it is spelled out and has more that way.
    pub(super) fn scroll_route(&self, step: isize) -> bool {
        if self.expanded != Spelled::Full {
            return false;
        }
        let (at, most) = (self.route_scroll.offset(), self.route_scroll.max_offset());
        let top = self.route_scroll.top_item();
        let to = if step > 0 && at.y > -most.y {
            top + 1
        } else if step < 0 && at.y < px(0.0) {
            top.saturating_sub(1)
        } else {
            return false;
        };
        self.route_scroll.scroll_to_top_of_item(to);
        true
    }

    /// Every jump of the way to the selected row, in a list that scrolls when it is long.
    pub(super) fn whole_way(&self, theme: &Theme) -> gpui_kit::AnyElement {
        let note = |text: &'static str| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(rpx(STEP))
                .pl(rpx(34.0))
                .bg(theme.primary.opacity(0.06))
                .text_size(rpx(12.0))
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        match self.route.as_ref().map(|(_, found)| found) {
            None | Some(Whole::Asked) => note("Working out the route…"),
            Some(Whole::None) => note("No route from where this pilot is."),
            Some(Whole::Found(legs)) if legs.is_empty() => note("Already there."),
            Some(Whole::Found(legs)) => div()
                .id("destination-route")
                .flex()
                .flex_col()
                .flex_none()
                .max_h(rpx(STEP * ROUTE_LINES))
                .overflow_y_scroll()
                .track_scroll(&self.route_scroll)
                .children(steps(legs, Lines::Jumps, &self.pictures, theme))
                .into_any_element(),
        }
    }
}
