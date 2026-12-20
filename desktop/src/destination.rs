//! The little window a shortcut opens to fly somewhere: type a system, a station or a pilot
//! the map follows, pick with the arrow keys, and Enter makes it the destination in the game. Like the alias
//! dialog it takes the keyboard, since it is there to be typed into; on Wayland it is a
//! layer-shell surface with the keyboard to itself, elsewhere a focused pop-up window.
//!
//! A key of its own, or `/zkill`, looks things up on zKillboard instead, see
//! [`crate::killboard`]: Tab keeps what is typed and goes on, Enter opens the page. From
//! there the fittings of what was lost can be looked through, see [`crate::fits`].

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Input, InputEvent, InputState, MoveLeft, MoveRight};
use gpui_kit::prelude::FluentBuilder as _;
use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyWindowHandle, App, AppContext, Bounds,
    ClipboardItem, Context, Div, Entity, FontWeight, Hsla, Image, ImageFormat, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, ScrollHandle, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Svg, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, div, img, point, pulsating_between, px, size, svg,
};

use crate::api::Routing;
use crate::api::{Client, PilotHit, StationHit, SystemHit};
use crate::fits::{self, Fit, Slot};
use crate::home::{Entrance, Leg, Mapped, Near, Shortcut, WayHome, Ways};
use crate::killboard::{self, Around, Board, Command, Kind, Only, PREFIX, Page, Part, Pill, Typed};
use crate::routing::Setting;
use crate::theme::HEADING;
use crate::ui::rpx;

const WIDTH: f32 = 620.0;
/// Room for the longest list: the window is see-through below a shorter one.
const HEIGHT: f32 = 920.0;
/// How much of that the longest list takes without a way spelled out under a row.
const LIST_HEIGHT: f32 = 720.0;
/// How many of each kind are listed: what fits without scrolling.
const SYSTEMS: usize = 4;
const MAPPED: usize = 3;
const PILOTS: usize = 3;
const NEAR: usize = 3;
const STATIONS: usize = 4;
/// How long typing has to rest before the server is asked.
const SETTLE: Duration = Duration::from_millis(120);
/// The same on zKillboard, where a lookup is one small question.
const SETTLE_BOARD: Duration = Duration::from_millis(50);
/// How much longer before EVE is, which is slower and not ours to hurry.
const SETTLE_EVE: Duration = Duration::from_millis(400);
/// The game's own art, from where its client downloads it: a file there is named by what
/// is in it, so an address stays good. The wreck is what zKillboard's icon is drawn from
/// (`res:/ui/texture/icons/38_16_28.png`), the other is the fitting window's
/// (`res:/ui/texture/windowicons/fitting.png`).
const WRECK_ICON: &str =
    "https://resources.eveonline.com/6a/6acfa2b60ebcf519_bc74c2b89ad9993dcec23421c50da33e";
const FITTING_ICON: &str =
    "https://resources.eveonline.com/43/439fabfbd5ff83a6_04cea292fed935409daf1ff2f58f14dd";
/// EVE takes no fewer letters than this.
const EVE_LETTERS: usize = 3;

/// Somewhere the autopilot can be pointed at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    System(SystemHit),
    Station(StationHit),
    /// A system the map draws, found by what the map calls it.
    Mapped(Mapped),
    /// One of the nearest places that have what was asked for.
    Near(Near),
    /// Wherever a pilot the map follows is right now.
    Pilot(PilotHit),
    /// The way home: where the gates end and the chain begins.
    Home(Entrance),
    /// Nowhere to fly to: a page on zKillboard to open.
    Killboard(Page),
}

impl Target {
    /// What the game takes as a destination: the system's id, or the station's.
    pub(crate) fn id(&self) -> i64 {
        match self {
            Target::System(system) => system.id,
            Target::Station(station) => station.id,
            // Where the gates end on the way there; with no way known, the system itself.
            Target::Mapped(mapped) => mapped
                .way
                .as_ref()
                .map_or(mapped.system.id, |way| way.solar_system_id),
            // Where the gates end when holes follow; else the station that has it, or
            // the system.
            Target::Near(near) => match (&near.way, &near.station) {
                (Some(way), _) if way.holes > 0 => way.solar_system_id,
                (_, Some(station)) => station.id,
                (_, None) => near.system.id,
            },
            Target::Pilot(pilot) => pilot.system.id,
            Target::Home(entrance) => entrance.solar_system_id,
            Target::Killboard(page) => page.id,
        }
    }

    /// What the autopilot ends up pointed at, by name: for a pilot, the system they are in.
    pub(crate) fn name(&self) -> &str {
        match self {
            Target::System(system) => &system.name,
            Target::Station(station) => &station.name,
            Target::Mapped(mapped) => mapped
                .way
                .as_ref()
                .map_or(&mapped.system.name, |way| &way.name),
            Target::Near(near) => match (&near.way, &near.station) {
                (Some(way), _) if way.holes > 0 => &way.name,
                (_, Some(station)) => &station.name,
                (_, None) => &near.system.name,
            },
            Target::Pilot(pilot) => &pilot.system.name,
            Target::Home(entrance) => &entrance.name,
            Target::Killboard(page) => &page.name,
        }
    }

    /// The web page a row opens, for one that is not flown to.
    fn page(&self) -> Option<&Page> {
        match self {
            Target::Killboard(page) => Some(page),
            _ => None,
        }
    }
}

/// What a destination does to the route that is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// It becomes the route.
    Replace,
    /// It goes on the end, as one more waypoint.
    Add,
}

/// What was picked, and what it does to the route.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Choice {
    pub target: Target,
    /// The systems to fly to first, in order, when the way goes through the map's holes.
    pub stops: Vec<(i64, String)>,
    pub route: Route,
    /// Whose autopilot: the character the dialog was on, `None` for everyone online.
    pub pilot: Option<String>,
}

/// What follows taking a row on zKillboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Tab: it is a pill, and the next thing is typed.
    TypeOn,
    /// Enter: the page all of it comes to is opened.
    Open,
}

/// How a hit was picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picked {
    /// Enter, or a click: the destination of the character the dialog is on.
    One,
    /// The destination of everyone online.
    Everyone,
    /// Ctrl+Enter: one more stop on that character's route.
    Waypoint,
    /// Alt+Enter: straight there by gate, whatever shortcut the map has.
    Direct,
}

/// What the dialog was closed with: a choice, or `None` for Esc.
pub(crate) type Done = Box<dyn Fn(Option<Choice>, &mut App)>;

/// A website a row can be looked up on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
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

/// The system a row is in the end, as the websites ask for it.
struct Place {
    id: i64,
    name: String,
    /// Where the row says: Dotlan draws a region by its name.
    region: Option<String>,
    wormhole: bool,
}

impl Place {
    fn of(system: &SystemHit) -> Place {
        // The classes past six are known space.
        let class = system.wormhole_class_id;
        Place {
            id: system.id,
            name: system.name.clone(),
            region: Some(system.region.clone()).filter(|region| !region.is_empty()),
            wormhole: class.map_or_else(|| is_j_space(&system.name), |class| class < 7),
        }
    }

    /// A system known by no more than what it is called.
    fn called(id: i64, name: &str) -> Place {
        Place {
            id,
            name: name.into(),
            region: None,
            wormhole: is_j_space(name),
        }
    }
}

/// Whether a system is called as those behind wormholes are: a J and six digits.
fn is_j_space(name: &str) -> bool {
    let digits = name.strip_prefix('J').unwrap_or_default();
    digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// One thing that can be done with a row, as Shift+Enter lists them.
#[derive(Debug, Clone, PartialEq)]
enum Act {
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

    fn label(&self) -> String {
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
    fn listed(target: &Target) -> Vec<Act> {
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
struct Menu {
    target: Target,
    acts: Vec<Act>,
    row: usize,
}

/// Works out the way home, off the main thread: it reads the map.
pub(crate) type FindHome = Arc<Ways>;

/// Whose autopilot is being set.
#[derive(Debug, Clone)]
pub(crate) struct Pilot {
    pub name: String,
    pub portrait: Option<Arc<Image>>,
}

/// Of the systems the map calls like `typed`, those whose alias starts with it, the one
/// called exactly that first. What a single letter finds: by name it would be half the map.
fn by_alias(mapped: Vec<Mapped>, typed: &str) -> Vec<Mapped> {
    let typed = typed.to_lowercase();
    let alias = |one: &Mapped| one.alias.as_deref().unwrap_or_default().to_lowercase();
    let mut found: Vec<Mapped> = mapped
        .into_iter()
        .filter(|one| alias(one).starts_with(&typed))
        .collect();
    found.sort_by_key(|one| alias(one) != typed);
    found
}

/// The whole way to a system, as far as it is known.
#[derive(Debug)]
enum Whole {
    Asked,
    None,
    Found(Vec<Leg>),
}

/// How the lines of a way are counted off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lines {
    /// A line for each stretch: so many jumps, or a hole.
    Stretches,
    /// A line for every jump, numbered.
    Jumps,
}

/// How much of the way to the selected row is spelled out under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spelled {
    No,
    /// Where the holes are taken, a line for each stretch.
    Stops,
    /// Every jump.
    Full,
}

/// How many jumps of a whole way show at once; the rest is scrolled to.
const ROUTE_LINES: f32 = 12.0;

/// The route settings listed to be changed.
#[derive(Debug, Default)]
struct Panel {
    /// `None` until they are read.
    routing: Option<Routing>,
    row: usize,
    /// Whether anything was changed, and the ways have to be worked out again.
    changed: bool,
}

/// Whether what is typed asks for the way home: `h`, `home`, or nothing yet, when home is
/// the one thing there is to offer.
fn asks_home(query: &str) -> bool {
    "home".starts_with(&query.trim().to_lowercase())
}

impl Target {
    /// The picture a row starts with, at CCP's image server: a station's type, a pilot's
    /// face. None for a system, which has its class instead.
    fn picture(&self) -> Option<(String, ImageFormat)> {
        match self {
            Target::Station(station) => station.type_id.map(|id| {
                (
                    format!("https://images.evetech.net/types/{id}/icon?size=64"),
                    ImageFormat::Png,
                )
            }),
            Target::Pilot(pilot) => Some((
                format!(
                    "https://images.evetech.net/characters/{}/portrait?size=64",
                    pilot.character_id
                ),
                ImageFormat::Jpeg,
            )),
            Target::Killboard(page) => page.picture(),
            Target::System(_) | Target::Mapped(_) | Target::Near(_) | Target::Home(_) => None,
        }
    }

    /// The system a way through the map's holes may be shorter to. None for what already
    /// knows its way.
    fn system_id(&self) -> Option<i64> {
        match self {
            Target::System(system) => Some(system.id),
            Target::Station(station) => station.solar_system_id,
            Target::Pilot(pilot) => Some(pilot.system.id),
            Target::Mapped(_) | Target::Near(_) | Target::Home(_) | Target::Killboard(_) => None,
        }
    }

    /// The system a row is in the end, which every jump of the way there can be spelled
    /// out to: whatever kind of place it is, and however it was found.
    fn ends_in(&self) -> Option<i64> {
        match self {
            Target::System(system) => Some(system.id),
            Target::Station(station) => station.solar_system_id,
            Target::Pilot(pilot) => Some(pilot.system.id),
            Target::Mapped(mapped) => Some(mapped.system.id),
            Target::Near(near) => Some(near.system.id),
            Target::Home(entrance) => Some(entrance.home_id),
            Target::Killboard(_) => None,
        }
    }

    /// That system, as the websites ask for it.
    fn place(&self) -> Option<Place> {
        match self {
            Target::System(system) => Some(Place::of(system)),
            Target::Mapped(mapped) => Some(Place::of(&mapped.system)),
            Target::Near(near) => Some(Place::of(&near.system)),
            Target::Pilot(pilot) => Some(Place::of(&pilot.system)),
            Target::Station(station) => {
                let id = station.solar_system_id?;
                Some(Place::called(id, &station.system_name))
            }
            Target::Home(entrance) => Some(Place::called(entrance.home_id, &entrance.home)),
            Target::Killboard(_) => None,
        }
    }

    /// The logo of who holds the system a row is, where anyone does.
    fn logo(&self) -> Option<(String, ImageFormat)> {
        let (Target::System(system)
        | Target::Near(Near {
            system,
            station: None,
            ..
        })) = self
        else {
            return None;
        };
        let holder = system.sovereignty.as_ref()?;
        Some((holder.logo(), ImageFormat::Png))
    }

    /// The heading a row is listed under. Home needs none: it is the one row of its kind.
    fn section(&self) -> Option<String> {
        match self {
            Target::System(_) => Some("Systems".into()),
            Target::Mapped(_) => Some("On the map".into()),
            Target::Near(near) => Some(format!("Nearest  ·  {}", near.label)),
            Target::Pilot(_) => Some("Pilots".into()),
            Target::Station(_) => Some("Stations".into()),
            Target::Killboard(page) => Some(page.kind.plural().into()),
            Target::Home(_) => None,
        }
    }
}

/// The fittings of what a zKillboard page lists, looked through one at a time.
struct Preview {
    /// Where the kills were asked for, which says whose answer one is.
    url: String,
    /// `None` until zKillboard has answered, then the ships or why there are none.
    found: Option<Result<Vec<Fit>, String>>,
    /// Which of them is shown.
    at: usize,
    /// Which of them was copied last, to say so until another is turned to.
    copied: Option<usize>,
}

impl Preview {
    fn fits(&self) -> &[Fit] {
        match &self.found {
            Some(Ok(fits)) => fits,
            _ => &[],
        }
    }
}

/// What a search found, before it is cut to what the list has room for.
#[derive(Debug, Default)]
struct Found {
    systems: Vec<SystemHit>,
    mapped: Vec<Mapped>,
    near: Vec<Near>,
    pilots: Vec<PilotHit>,
    stations: Vec<StationHit>,
}

/// Systems first, then the map's own, then the nearest of what was asked for, then pilots,
/// then stations; the nearest before them all when it was asked for by what it is. Each cut to what the
/// list has room for.
fn listed(found: Found) -> Vec<Target> {
    let systems = found.systems.into_iter().take(SYSTEMS).map(Target::System);
    let mapped = found.mapped.into_iter().take(MAPPED).map(Target::Mapped);
    let leads = found.near.first().is_some_and(|near| near.leads);
    let near = found.near.into_iter().take(NEAR).map(Target::Near);
    let pilots = found.pilots.into_iter().take(PILOTS).map(Target::Pilot);
    let stations = found
        .stations
        .into_iter()
        .take(STATIONS)
        .map(Target::Station);
    let (first, later) = if leads {
        (Some(near), None)
    } else {
        (None, Some(near))
    };
    first
        .into_iter()
        .flatten()
        .chain(systems)
        .chain(mapped)
        .chain(later.into_iter().flatten())
        .chain(pilots)
        .chain(stations)
        .collect()
}

/// The pilots named like `query`, those whose name starts with it first. Never `flying`:
/// nobody flies to where they are.
fn pilots_named(pilots: &[PilotHit], query: &str, flying: Option<&str>) -> Vec<PilotHit> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(bool, &PilotHit)> = pilots
        .iter()
        .filter(|pilot| flying.is_none_or(|name| !pilot.name.eq_ignore_ascii_case(name)))
        .filter_map(|pilot| {
            let name = pilot.name.to_lowercase();
            name.contains(&query)
                .then(|| (!name.starts_with(&query), pilot))
        })
        .collect();
    found.sort_by_key(|(inside, _)| *inside);
    found.into_iter().map(|(_, pilot)| pilot.clone()).collect()
}

/// The row `step` away from `selected` in a list of `len`, going round at either end.
fn stepped(selected: usize, step: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let len = isize::try_from(len).unwrap_or(isize::MAX);
    let at = isize::try_from(selected).unwrap_or(0);
    usize::try_from((at + step).rem_euclid(len)).unwrap_or(0)
}

pub(crate) struct DestinationDialog {
    client: Client,
    /// The map whose pilots can be flown to, and whose route settings are gone by.
    map_id: Option<i64>,
    /// The characters the destination can go to, Tab going from one to the next; none
    /// known means everyone online.
    pilots: Vec<Pilot>,
    /// Which of them it is for.
    current: usize,
    /// The pilots the map follows who are online, read once when the dialog opens.
    on_map: Vec<PilotHit>,
    /// The pictures rows start with, by address: `None` while one is on its way, or was
    /// not to be had.
    pictures: HashMap<String, Option<Arc<Image>>>,
    find_home: FindHome,
    /// Counts the ways home asked for, as `asked` counts searches.
    home_asked: u64,
    input: Entity<InputState>,
    hits: Vec<Target>,
    /// The ways through the map's holes to what is listed, by system.
    shortcuts: HashMap<i64, Shortcut>,
    /// The way home, once it is worked out.
    home: Option<WayHome>,
    selected: usize,
    /// Whether the way to the selected row is spelled out under it.
    expanded: Spelled,
    /// The whole way to a system, once it is asked for: which system, and the way when it
    /// is worked out, `None` inside when there is none.
    route: Option<(i64, Whole)>,
    route_scroll: ScrollHandle,
    /// The route settings, while they are listed in place of what was found.
    settings: Option<Panel>,
    /// What can be done with one row, while that is listed in place of what was found.
    menu: Option<Menu>,
    /// Counts the searches asked for, so an answer that comes back late is dropped.
    asked: u64,
    searching: bool,
    /// EVE was only asked for the exact name typed: none of the account's characters lets
    /// it search by part of one.
    whole_names: bool,
    /// What was picked on zKillboard so far, while it is that which is searched.
    board: Option<Board>,
    /// The commands that what is typed may be the start of, listed in place of the hits.
    suggested: Vec<Command>,
    /// The name looked up on zKillboard last, and what was found for those before it.
    asked_for: Option<Part>,
    answers: HashMap<Part, Vec<Page>>,
    /// The search whose answer is listed, by its count in `asked`. With another one out,
    /// the rows are left over from the letters before.
    listed: Option<u64>,
    /// The fittings of what the page lists, while they are looked through.
    preview: Option<Preview>,
    /// Enter pressed while a search was out: what to do with its first hit.
    waiting: Option<Picked>,
    /// The choice is made and the window is to go at the next frame.
    dismiss: bool,
    done: Option<Done>,
    _subscription: Subscription,
}

impl DestinationDialog {
    fn new(opening: Opening, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let Opening {
            client,
            map_id,
            pilots,
            find_home,
            start,
            done,
        } = opening;
        let board = (start == Start::Zkill).then(Board::default);
        let placeholder = board.as_ref().map_or(PLACEHOLDER, Board::placeholder);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.waiting = None;
                this.search(window, cx);
            }
        });
        let mut dialog = DestinationDialog {
            client,
            map_id,
            pilots,
            current: 0,
            on_map: Vec::new(),
            pictures: HashMap::new(),
            find_home,
            home_asked: 0,
            input,
            hits: Vec::new(),
            shortcuts: HashMap::new(),
            home: None,
            selected: 0,
            expanded: Spelled::No,
            route: None,
            route_scroll: ScrollHandle::new(),
            settings: None,
            menu: None,
            asked: 0,
            searching: false,
            whole_names: false,
            board,
            suggested: Vec::new(),
            asked_for: None,
            answers: HashMap::new(),
            listed: None,
            preview: None,
            waiting: None,
            dismiss: false,
            done: Some(done),
            _subscription: subscription,
        };
        dialog.find_way_home(window, cx);
        if dialog.board.is_some() {
            dialog.fetch_icons(cx);
        }
        if let Some(map_id) = map_id {
            dialog.read_pilots(map_id, window, cx);
        }
        dialog
    }

    /// Ask the map who is online and where. Someone who may not see that has no pilots to
    /// pick, and the rest of the search is as it was.
    fn read_pilots(&mut self, map_id: i64, window: &mut Window, cx: &mut Context<'_, Self>) {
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

    fn pilot(&self) -> Option<&Pilot> {
        self.pilots.get(self.current)
    }

    /// Work out the way home for the character the dialog is on, which reads the map.
    fn find_way_home(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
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
    fn cycle(&mut self, step: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.pilots.len() < 2 {
            return;
        }
        self.current = stepped(self.current, step, self.pilots.len());
        self.find_way_home(window, cx);
        self.search(window, cx);
    }

    /// Look up what is typed: places to fly to, or what zKillboard has, when it is that
    /// which is searched. Commands are taken as they are completed.
    fn search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        loop {
            // Only once it is zKillboard that is searched.
            if self.board.is_some() {
                self.fetch_icons(cx);
            }
            let text = self.input.read(cx).value();
            let typed = Typed::read(&text, self.board.as_ref());
            if !matches!(typed, Typed::Word(_)) {
                self.suggested.clear();
            }
            match typed {
                Typed::Taken(Command::Fits, _) => {
                    self.set_text("", window, cx);
                    return self.show_fits(window, cx);
                }
                Typed::Taken(command, rest) => {
                    self.command(command);
                    self.set_text(rest, window, cx);
                }
                Typed::Word(word) => return self.suggest(word, cx),
                Typed::Then("", rest) => self.set_text(rest, window, cx),
                Typed::Then(name, rest) => {
                    self.look_up(name, window, cx);
                    // Until it is known who is meant, the rest has to wait.
                    if !self.settled() || self.hits.is_empty() {
                        return;
                    }
                    self.lock();
                    self.set_text(rest, window, cx);
                }
                Typed::Name(name) if self.board.is_some() => {
                    // A word like "losses" needs no slash here: it is listed above the
                    // names that start the same.
                    let words = self.board.as_ref().map(|board| board.words(name));
                    self.suggested = words.unwrap_or_default();
                    return self.look_up(name, window, cx);
                }
                Typed::Name(name) => {
                    // A command needs no slash either: it is listed over the places that
                    // start the same. Not for one letter, which too much starts with.
                    let name = name.trim();
                    let word = name.chars().count() >= 2 && !name.contains(char::is_whitespace);
                    let offered = Board::offered(None);
                    self.suggested = if word {
                        Command::like(name, &offered)
                    } else {
                        Vec::new()
                    };
                    if !self.suggested.is_empty() {
                        self.fetch_icons(cx);
                    }
                    return self.search_places(name, cx);
                }
            }
        }
    }

    /// Put `text` in the field, as if it had been all that was typed.
    fn set_text(&self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let placeholder = self.board.as_ref().map_or(PLACEHOLDER, Board::placeholder);
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(text.to_string(), window, cx);
        });
    }

    /// Stop listing what was found, and drop what is still to come.
    fn forget_hits(&mut self) {
        self.asked += 1;
        self.asked_for = None;
        self.searching = false;
        self.whole_names = false;
        self.hits.clear();
        self.shortcuts.clear();
        self.forget_route();
        self.expanded = Spelled::No;
        self.selected = 0;
    }

    /// List the commands that start with `word`. They are known, so they are there at once.
    fn suggest(&mut self, word: &str, cx: &mut Context<'_, Self>) {
        let like = Command::like(word, &Board::offered(self.board.as_ref()));
        if like != self.suggested || like.is_empty() {
            self.forget_hits();
            self.suggested = like;
        }
        self.fetch_icons(cx);
        cx.notify();
    }

    fn command(&mut self, command: Command) {
        self.forget_hits();
        self.suggested.clear();
        let board = self.board.get_or_insert_default();
        match command {
            // Fittings are shown by whoever asks for them, which takes the window.
            Command::Zkill | Command::Fits => {}
            Command::Kind(kind) => board.open = Some(kind),
            Command::Only(only) => board.add(Pill::Only(only)),
        }
    }

    /// Which of the hits is selected: the words that what is typed may be come before them.
    fn hit(&self) -> Option<usize> {
        self.selected.checked_sub(self.suggested.len())
    }

    /// Make a pill of the row that is selected.
    fn lock(&mut self) {
        let hit = self.hit().and_then(|at| self.hits.get(at));
        let page = hit.and_then(Target::page).cloned();
        if let (Some(page), Some(board)) = (page, &mut self.board) {
            board.add(Pill::Page(page));
        }
        self.forget_hits();
    }

    /// Enter or Tab on zKillboard, or on a command: take the row that is selected, and
    /// with `open` go on to the page all of it comes to. Tab only takes, to type on.
    fn enter(&mut self, then: Then, window: &mut Window, cx: &mut Context<'_, Self>) {
        let open = then == Then::Open;
        if let Some(command) = self.suggested.get(self.selected).copied() {
            if command == Command::Fits {
                self.set_text("", window, cx);
                return self.show_fits(window, cx);
            }
            self.command(command);
            self.set_text("", window, cx);
            self.search(window, cx);
            // A kind is only the start of a name.
            if !(open && matches!(command, Command::Only(_))) {
                return;
            }
        } else if !self.input.read(cx).value().trim().is_empty() {
            if !self.settled() && !self.seen() {
                // Kept in the terms of a destination: a waypoint is what goes on.
                self.waiting = Some(if open { Picked::Waypoint } else { Picked::One });
                return;
            }
            if self.hits.is_empty() {
                return;
            }
            self.lock();
            self.set_text("", window, cx);
            self.search(window, cx);
            if !open {
                return;
            }
        }
        if let Some(url) = self.board.as_ref().and_then(Board::url) {
            cx.open_url(&url);
            self.close(None, window, cx);
        }
    }

    /// Ask zKillboard for the kills the page lists, and show what was fitted to the first.
    fn show_fits(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(url) = self.board.as_ref().and_then(Board::kills_url) else {
            return;
        };
        self.forget_hits();
        self.suggested.clear();
        self.preview = Some(Preview {
            url: url.clone(),
            found: None,
            at: 0,
            copied: None,
        });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn({
                    let url = url.clone();
                    async move { fits::fetch(&url).map_err(|err| err.to_string()) }
                })
                .await;
            this.update(cx, |this, cx| {
                // Closed since, or asked again for another page.
                let Some(preview) = this.preview.as_mut().filter(|one| one.url == url) else {
                    return;
                };
                preview.found = Some(found);
                this.fetch_fit_pictures(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The next fitting, or the one before, round at either end.
    fn step_fit(&mut self, step: isize, cx: &mut Context<'_, Self>) {
        if let Some(preview) = &mut self.preview {
            preview.at = stepped(preview.at, step, preview.fits().len());
            self.fetch_fit_pictures(cx);
            cx.notify();
        }
    }

    /// The pictures of the fitting that is shown and of the one after it, so that one is
    /// there when it is turned to.
    fn fetch_fit_pictures(&mut self, cx: &mut Context<'_, Self>) {
        let Some(preview) = &self.preview else {
            return;
        };
        let fits = preview.fits().iter().skip(preview.at).take(2);
        let wanted = fits.flat_map(Fit::pictures);
        let wanted = wanted.map(|url| (url, ImageFormat::Png)).collect();
        self.fetch(wanted, cx);
    }

    /// The keys while fittings are looked through: they take them all.
    fn preview_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        cx.stop_propagation();
        let back = event.keystroke.modifiers.shift;
        match event.keystroke.key.as_str() {
            // Back to the page they are of.
            "escape" | "backspace" => {
                self.preview = None;
                cx.notify();
            }
            "enter" => {
                let preview = self.preview.as_ref();
                let fit = preview.and_then(|preview| preview.fits().get(preview.at));
                if let Some(url) = fit.map(Fit::url) {
                    cx.open_url(&url);
                    self.close(None, window, cx);
                }
            }
            // The fitting as EFT writes it, for the game's fitting window or a tool.
            "c" => {
                let Some(preview) = &mut self.preview else {
                    return;
                };
                if let Some(fit) = preview.fits().get(preview.at) {
                    cx.write_to_clipboard(ClipboardItem::new_string(fit.eft.clone()));
                    preview.copied = Some(preview.at);
                    cx.notify();
                }
            }
            "tab" => self.step_fit(if back { -1 } else { 1 }, cx),
            "right" | "down" => self.step_fit(1, cx),
            "left" | "up" => self.step_fit(-1, cx),
            _ => {}
        }
    }

    /// Backspace with nothing typed: take the last pill back, or leave zKillboard.
    fn take_back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.board.as_mut().is_some_and(Board::take_back) {
            self.board = None;
        }
        self.forget_hits();
        self.set_text("", window, cx);
        self.search(window, cx);
    }

    /// Ask the server for places called `query`, once the typing rests.
    fn search_places(&mut self, query: &str, cx: &mut Context<'_, Self>) {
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

    /// Look `name` up for zKillboard: what the server knows first, then whoever EVE adds.
    fn look_up(&mut self, name: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let part = Part {
            kind: self.board.as_ref().and_then(|board| board.open),
            name: name.split_whitespace().collect::<Vec<_>>().join(" "),
            narrows: self.board.as_ref().is_some_and(Board::narrows),
        };
        // Only what comes after it was typed on.
        if self.asked_for.as_ref() == Some(&part) {
            return;
        }
        self.asked += 1;
        let asked = self.asked;
        let letters = part.name.chars().count();
        self.asked_for = Some(part.clone());
        self.whole_names = false;
        self.selected = 0;
        cx.notify();
        if let Some(pages) = self.answers.get(&part).cloned() {
            self.searching = false;
            self.listed = Some(asked);
            return self.show_pages(pages, cx);
        }
        // What is listed stays until the answer is in, so the list does not blink with
        // every letter: the search icon says that it is on its way.
        self.searching = letters >= 2;
        if !self.searching {
            self.hits.clear();
            return;
        }
        let client = self.client.clone();
        let ways = Arc::clone(&self.find_home);
        let ask_eve = part.asks_eve() && letters >= EVE_LETTERS;
        cx.spawn_in(window, async move |this, cx| {
            let current = |this: &Self| this.asked == asked;
            cx.background_executor().timer(SETTLE_BOARD).await;
            if !this.read_with(cx, |this, _| current(this)).unwrap_or(false) {
                return;
            }
            let known = cx
                .background_spawn({
                    let (client, part) = (client.clone(), part.clone());
                    async move {
                        let mapped = |name: &str| {
                            let called = ways.called(name, None).into_iter();
                            called
                                .filter_map(|one| Some((one.alias?, one.system)))
                                .collect()
                        };
                        part.known(&client, &mapped)
                    }
                })
                .await;
            let shown = this.update_in(cx, |this, window, cx| {
                if current(this) {
                    this.searching = ask_eve;
                    if !ask_eve {
                        this.remember(&part, &known);
                    }
                    this.show_pages(known.clone(), cx);
                    // Enter from before this was listed still waits for EVE: it was
                    // for the name, not for a row nobody had seen yet.
                    this.carry_on(window, cx);
                    this.listed = Some(asked);
                }
            });
            if shown.is_err() || !ask_eve {
                return;
            }
            cx.background_executor().timer(SETTLE_EVE).await;
            if !this.read_with(cx, |this, _| current(this)).unwrap_or(false) {
                return;
            }
            let found = cx
                .background_spawn({
                    let part = part.clone();
                    async move {
                        let found = client.lookup_subjects(&part.name).ok()?;
                        Some((found.by_part, part.with_people(&known, found.subjects)))
                    }
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                if !current(this) {
                    return;
                }
                this.searching = false;
                // Without an answer, whoever was known stays.
                if let Some((by_part, pages)) = found {
                    this.whole_names = !by_part;
                    this.remember(&part, &pages);
                    this.show_pages(pages, cx);
                }
                this.carry_on(window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Keep what was found, so it is there at once the next time. Not that nothing was: that
    /// may have been the connection.
    fn remember(&mut self, part: &Part, pages: &[Page]) {
        if !pages.is_empty() {
            self.answers.insert(part.clone(), pages.to_vec());
        }
    }

    /// An answer is in: go on with what was typed or pressed before it was.
    fn carry_on(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.search(window, cx);
        if let Some(picked) = self.waiting.take() {
            let then = if picked == Picked::Waypoint {
                Then::Open
            } else {
                Then::TypeOn
            };
            self.enter(then, window, cx);
        }
    }

    /// Whether the row that is selected is one that was seen: listed for the name as it is
    /// typed now. Enter takes it as it is, and does not wait for whoever EVE may still put
    /// above it.
    fn seen(&self) -> bool {
        self.listed == Some(self.asked) && !self.hits.is_empty()
    }

    /// Whether the row that is selected is the one that is meant: the answer is in, or it
    /// was typed out or turned to, whoever else EVE may still add.
    fn settled(&self) -> bool {
        let first = self.hits.first().and_then(Target::page);
        let exactly = first
            .zip(self.asked_for.as_ref())
            .is_some_and(|(page, part)| part.names(page));
        !self.searching || exactly || (self.selected > 0 && !self.hits.is_empty())
    }

    /// List what was found, with the row that was selected still selected.
    fn show_pages(&mut self, pages: Vec<Page>, cx: &mut Context<'_, Self>) {
        let words = self.suggested.len();
        let turned_to = self.hit().filter(|_| self.selected > 0);
        let was = turned_to.and_then(|at| self.hits.get(at).cloned());
        self.hits = pages.into_iter().map(Target::Killboard).collect();
        // A word that is selected stays so; a row that was turned to is found again.
        if self.selected >= words {
            let at = was.and_then(|was| self.hits.iter().position(|hit| *hit == was));
            self.selected = at.map_or(0, |at| at + words);
        }
        self.fetch_pictures(cx);
        cx.notify();
    }

    /// Fetch the pictures of what is listed, once each. A row shows its icon until then.
    fn fetch_pictures(&mut self, cx: &mut Context<'_, Self>) {
        let pictures = self.hits.iter().filter_map(Target::picture);
        let logos = self.hits.iter().filter_map(Target::logo);
        // And of who holds each stop on a way through the map.
        let stops = self.shortcuts.values().flat_map(|shortcut| &shortcut.legs);
        let held = stops.filter_map(|leg| leg.system.as_ref()?.sovereignty.as_ref());
        let logos = logos.chain(held.map(|holder| (holder.logo(), ImageFormat::Png)));
        let wanted: Vec<_> = pictures.chain(logos).collect();
        self.fetch(wanted, cx);
    }

    /// Fetch pictures by their address, once each.
    /// The icons that say what is zKillboard and what is a fitting.
    fn fetch_icons(&mut self, cx: &mut Context<'_, Self>) {
        let icons = [WRECK_ICON, FITTING_ICON];
        self.fetch(icons.map(|url| (url.into(), ImageFormat::Png)).into(), cx);
    }

    fn fetch(&mut self, wanted: Vec<(String, ImageFormat)>, cx: &mut Context<'_, Self>) {
        // A test asks nothing of the internet.
        if cfg!(test) {
            return;
        }
        for (url, format) in wanted {
            if self.pictures.contains_key(&url) {
                continue;
            }
            self.pictures.insert(url.clone(), None);
            let fetch = cx.background_spawn({
                let url = url.clone();
                async move {
                    // With a timeout, so a stalled download never holds a thread for good.
                    let agent = ureq::Agent::config_builder()
                        .timeout_global(Some(Duration::from_secs(10)))
                        .build()
                        .new_agent();
                    let mut response = agent.get(&url).call().ok()?;
                    let bytes = response.body_mut().read_to_vec().ok()?;
                    Some(Arc::new(Image::from_bytes(format, bytes)))
                }
            });
            cx.spawn(async move |this, cx| {
                if let Some(picture) = fetch.await {
                    this.update(cx, |this, cx| {
                        this.pictures.insert(url, Some(picture));
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
    }

    /// The way through the map's holes to the row at `index`, where there is one.
    fn shortcut(&self, index: usize) -> Option<&Shortcut> {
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

    fn choose(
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
    fn take(&mut self, target: Target, picked: Picked, cx: &mut Context<'_, Self>) {
        let choice = self.choice(target, picked);
        self.finish(Some(choice), cx);
    }

    fn close(&mut self, choice: Option<Choice>, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.finish(choice, cx);
        window.remove_window();
    }

    fn finish(&mut self, choice: Option<Choice>, cx: &mut Context<'_, Self>) {
        if let Some(done) = self.done.take() {
            done(choice, cx);
        }
    }

    /// Right spells out the way to the selected row, left puts it away. They are caught
    /// as the input's own actions, before it moves in what is typed; where there is no way
    /// to show or to put away, they are left to it.
    fn spell_out(&mut self, cx: &mut Context<'_, Self>) {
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

    fn put_away(&mut self, cx: &mut Context<'_, Self>) {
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
    fn forget_route(&mut self) {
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
    fn scroll_route(&self, step: isize) -> bool {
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

    /// List the route settings in place of what was found, or put them away again.
    fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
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
    fn nudge(&mut self, step: isize, cx: &mut Context<'_, Self>) {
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

    /// List what can be done with the row that is selected.
    fn open_menu(&mut self, cx: &mut Context<'_, Self>) {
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
    fn menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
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

    /// The keys while the settings are listed: they take them all.
    fn settings_key(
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

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.settings.is_some() {
            return self.settings_key(event, window, cx);
        }
        if self.menu.is_some() {
            return self.menu_key(event, window, cx);
        }
        if self.preview.is_some() {
            return self.preview_key(event, window, cx);
        }
        if event.keystroke.key == "," && event.keystroke.modifiers.control {
            cx.stop_propagation();
            return self.toggle_settings(window, cx);
        }
        // On zKillboard Alt and a letter is a filter, or the fittings, without typing it.
        let keys = event.keystroke.modifiers;
        if let Some(board) = &mut self.board
            && keys.alt
            && !keys.control
        {
            let only = match event.keystroke.key.as_str() {
                "l" => Some(Only::Losses),
                "k" => Some(Only::Kills),
                "s" => Some(Only::Solo),
                "f" => {
                    cx.stop_propagation();
                    return self.show_fits(window, cx);
                }
                _ => None,
            };
            if let Some(only) = only {
                cx.stop_propagation();
                board.toggle(only);
                return cx.notify();
            }
        }
        let step = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                return self.close(None, window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                let keys = event.keystroke.modifiers;
                // Shift+Enter lists all there is to do with a place.
                if keys.shift && self.board.is_none() && self.hit().is_some() {
                    return self.open_menu(cx);
                }
                let picked = match (keys.control, keys.alt) {
                    (true, _) => Picked::Waypoint,
                    (false, true) => Picked::Direct,
                    (false, false) => Picked::One,
                };
                // On zKillboard Enter takes what is selected, as Tab does, and once more
                // opens the page; Shift+Enter does both at once. A command is only taken.
                if self.board.is_some() {
                    let then = if keys.shift { Then::Open } else { Then::TypeOn };
                    return self.enter(then, window, cx);
                }
                if self.selected < self.suggested.len() {
                    return self.enter(Then::TypeOn, window, cx);
                }
                // What is listed is still for what was typed before: wait for the answer.
                if self.searching {
                    self.waiting = Some(picked);
                    return;
                }
                return self.choose(self.selected, picked, window, cx);
            }
            // Held down to clear the name, it stops at the pills.
            "backspace"
                if self.board.is_some()
                    && !event.is_held
                    && self.input.read(cx).value().is_empty() =>
            {
                cx.stop_propagation();
                return self.take_back(window, cx);
            }
            // Completes what is typed, as in a shell.
            "tab" if self.board.is_some() || self.selected < self.suggested.len() => {
                cx.stop_propagation();
                if !self.input.read(cx).value().is_empty() {
                    self.enter(Then::TypeOn, window, cx);
                }
                return;
            }
            "tab" => {
                cx.stop_propagation();
                let step = if event.keystroke.modifiers.shift {
                    -1
                } else {
                    1
                };
                return self.cycle(step, window, cx);
            }
            "down" => 1,
            "up" => -1,
            _ => return,
        };
        cx.stop_propagation();
        // A whole way that runs on is read to its end before the next row is turned to.
        if self.scroll_route(step) {
            return cx.notify();
        }
        self.selected = stepped(self.selected, step, self.hits.len() + self.suggested.len());
        // The whole way was this row's: the next one starts with its stops.
        if self.expanded == Spelled::Full {
            self.expanded = Spelled::Stops;
        }
        cx.notify();
    }
}

const ROW: f32 = 34.0;
const HEADING_ROW: f32 = 24.0;
/// One line of a fitting, which has more of them than a list has rows.
const MODULE_ROW: f32 = 26.0;

/// The line that names the kind of rows under it.
fn heading(label: &str, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .items_end()
        .h(rpx(HEADING_ROW))
        .px(rpx(14.0))
        .pb(rpx(4.0))
        .font_family(HEADING)
        .text_size(rpx(10.5))
        .text_color(theme.muted_foreground.opacity(0.8))
        .child(label.to_uppercase())
}

fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(rpx(size))
        .flex_none()
        .text_color(color)
}

/// A key as the footer shows it.
fn keycap(theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(rpx(18.0))
        .min_w(rpx(18.0))
        .px(rpx(4.0))
        .rounded(px(2.0))
        .border_1()
        .border_color(theme.foreground.opacity(0.16))
        .bg(theme.foreground.opacity(0.05))
        .font_family(HEADING)
        .text_size(rpx(11.0))
        .text_color(theme.foreground.opacity(0.8))
}

/// Keys and what they do, for the footer.
fn hint(keys: Vec<Div>, what: &'static str, theme: &Theme) -> Div {
    div()
        // Found by what it says, where a test measures the line.
        .debug_selector(|| what.to_string())
        .flex()
        .items_center()
        .gap(rpx(4.0))
        .children(keys)
        .child(
            div()
                .ml(rpx(2.0))
                .text_size(rpx(11.5))
                .text_color(theme.muted_foreground)
                .child(what),
        )
}

fn jumps(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// The square a row starts with: a system's class, the picture of a station or a pilot
/// once it is in, or an icon for what else it is.
fn lead(target: &Target, picture: Option<Arc<Image>>, theme: &Theme) -> Div {
    if let Some(picture) = picture {
        return div()
            .flex_none()
            .flex()
            .justify_center()
            .w(rpx(30.0))
            .child(img(picture).size(rpx(24.0)).rounded(px(2.0)));
    }
    let (color, inside) = match target {
        Target::System(system)
        | Target::Mapped(Mapped { system, .. })
        | Target::Near(Near {
            system,
            station: None,
            ..
        }) => {
            let (label, color) =
                crate::theme::class_meta(system.wormhole_class_id, Some(system.security));
            (color, div().child(label).into_any_element())
        }
        Target::Near(near) => {
            let (_, color) = crate::theme::class_meta(None, Some(near.system.security));
            (
                color,
                icon("icons/building-2.svg", 13.0, color).into_any_element(),
            )
        }
        Target::Station(station) => {
            let (_, color) = crate::theme::class_meta(None, Some(station.security));
            (
                color,
                icon("icons/building-2.svg", 13.0, color).into_any_element(),
            )
        }
        Target::Pilot(pilot) => {
            let (_, color) = crate::theme::class_meta(
                pilot.system.wormhole_class_id,
                Some(pilot.system.security),
            );
            (
                color,
                icon("icons/user.svg", 13.0, color).into_any_element(),
            )
        }
        Target::Killboard(page) => match (page.class, page.kind) {
            (Some((class, security)), _) => {
                let (label, color) = crate::theme::class_meta(class, Some(security));
                (color, div().child(label).into_any_element())
            }
            (None, kind) => {
                let path = if kind == Kind::Pilot {
                    "icons/user.svg"
                } else {
                    "icons/building-2.svg"
                };
                let color = theme.muted_foreground;
                (color, icon(path, 13.0, color).into_any_element())
            }
        },
        Target::Home(_) => (
            theme.primary,
            icon("icons/house.svg", 13.0, theme.primary).into_any_element(),
        ),
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(rpx(30.0))
        .h(rpx(20.0))
        .rounded(px(2.0))
        .border_1()
        .border_color(color.opacity(0.35))
        .bg(color.opacity(0.12))
        .font_family(HEADING)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(rpx(11.0))
        .text_color(color)
        .child(inside)
}

/// What a row says on the right: where it is, or how far.
fn detail(target: &Target, shortcut: Option<&Shortcut>) -> String {
    if let Some(shortcut) = shortcut {
        let far = match shortcut.by_gate {
            Some(by_gate) => format!(
                "{} instead of {by_gate}",
                jumps(shortcut.jumps, "jump", "jumps")
            ),
            None => jumps(shortcut.jumps, "jump", "jumps"),
        };
        return match shortcut.stops.first() {
            Some((_, entrance)) => format!("via {entrance}  ·  {far}"),
            None => format!("{far} through the hole here"),
        };
    }
    match target {
        // The region, and who holds the system where anyone does.
        Target::System(system) => match &system.sovereignty {
            Some(holder) => format!("{}  ·  {}", holder.name(), system.region),
            None => system.region.clone(),
        },
        Target::Mapped(mapped) => distance(
            mapped.way.as_ref(),
            mapped.from_here,
            "No way there on the map",
        ),
        Target::Near(near) => distance(near.way.as_ref(), near.from_here, "Here"),
        Target::Station(station) if station.is_trade_hub => {
            format!("Trade hub  ·  {}", station.system_name)
        }
        Target::Station(station) => station.system_name.clone(),
        Target::Pilot(pilot) => match &pilot.docked_at {
            Some(docked) => format!("{}  ·  {docked}", pilot.system.name),
            None => pilot.system.name.clone(),
        },
        Target::Killboard(page) => page
            .detail
            .clone()
            .unwrap_or_else(|| page.kind.label().into()),
        Target::Home(entrance) => match entrance.holes {
            0 => jumps(entrance.gates, "jump", "jumps"),
            holes => format!(
                "{}  ·  {}",
                jumps(entrance.gates, "jump", "jumps"),
                jumps(holes, "hole", "holes")
            ),
        },
    }
}

/// How far a way is, as a row says it; `none` when there is no way to tell of.
fn distance(way: Option<&Entrance>, from_here: Option<usize>, none: &str) -> String {
    match (way, from_here) {
        (Some(way), _) if way.holes > 0 => format!(
            "via {}  ·  {}  ·  {}",
            way.name,
            jumps(way.gates, "jump", "jumps"),
            jumps(way.holes, "hole", "holes")
        ),
        (Some(way), _) => jumps(way.gates, "jump", "jumps"),
        (None, Some(n)) => format!("{} through the hole here", jumps(n, "jump", "jumps")),
        (None, None) => none.to_string(),
    }
}

/// What a row is called, with a quieter word beside it where one helps.
fn name(target: &Target, muted: Hsla) -> Div {
    match target {
        // Home, and in a quieter voice where the gates leave off for it.
        Target::Home(entrance) => div()
            .flex()
            .items_baseline()
            .gap(rpx(6.0))
            .child("Home")
            .when(entrance.holes > 0, |d| {
                d.child(div().text_color(muted.opacity(0.7)).child("via"))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(muted)
                    .child(entrance.name.clone()),
            ),
        // What the map calls it, and in a quieter voice what it is.
        Target::Mapped(mapped) => {
            let alias = mapped.alias.clone();
            div()
                .flex()
                .items_baseline()
                .gap(rpx(6.0))
                .children(alias.map(|alias| div().flex_none().child(alias)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(mapped.alias.is_some(), |d| d.text_color(muted))
                        .child(mapped.system.name.clone()),
                )
        }
        // The pilot, and in a quieter voice whose they are.
        Target::Pilot(pilot) => div()
            .flex()
            .items_baseline()
            .gap(rpx(6.0))
            .child(div().min_w_0().truncate().child(pilot.name.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(rpx(11.5))
                    .text_color(muted)
                    .child(format!("[{}]", pilot.ticker)),
            ),
        Target::Killboard(page) => div()
            .flex()
            .items_baseline()
            .gap(rpx(6.0))
            .child(div().min_w_0().truncate().child(page.name.clone()))
            .children(page.beside.clone().map(|beside| {
                div()
                    .flex_none()
                    .text_size(rpx(11.5))
                    .text_color(muted)
                    .child(beside)
            })),
        // The station that has it and where it is; or the system and who holds it.
        Target::Near(near) => {
            let (called, beside) = match &near.station {
                Some(station) => {
                    let more = match near.more {
                        0 => String::new(),
                        n => format!("  +{n}"),
                    };
                    (station.name.clone(), format!("{}{more}", near.system.name))
                }
                None => (
                    near.system.name.clone(),
                    near.system
                        .sovereignty
                        .as_ref()
                        .map_or_else(|| near.system.region.clone(), |s| s.name().to_string()),
                ),
            };
            div()
                .flex()
                .items_baseline()
                .gap(rpx(6.0))
                .child(div().min_w_0().truncate().child(called))
                .child(
                    div()
                        .flex_none()
                        .text_size(rpx(11.5))
                        .text_color(muted)
                        .child(beside),
                )
        }
        other => div().truncate().child(other.name().to_string()),
    }
}

/// A row of the list, without what is in it.
fn line(
    index: usize,
    selected: usize,
    theme: &Theme,
    cx: &mut Context<'_, DestinationDialog>,
) -> Stateful<Div> {
    let chosen = index == selected;
    div()
        .id(("destination-hit", index))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(rpx(10.0))
        .h(rpx(ROW))
        .px(rpx(12.0))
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
        .hover(|d| d.bg(theme.foreground.opacity(0.06)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.choose(index, Picked::One, window, cx);
            }),
        )
}

/// A command that can be completed, with what it does.
fn command_row(
    index: usize,
    (command, slash): (Command, &'static str),
    picture: Option<Arc<Image>>,
    selected: usize,
    theme: &Theme,
    cx: &mut Context<'_, DestinationDialog>,
) -> impl IntoElement + use<> {
    let chosen = index == selected;
    line(index, selected, theme, cx)
        .children(picture.map(|one| img(one).flex_none().size(rpx(18.0))))
        .child(
            div()
                .flex_none()
                .w(rpx(90.0))
                .text_color(theme.primary)
                .child(match (slash, command.word()) {
                    // Typed after a slash it is a command, by itself a word like any other.
                    ("", word) => format!("{}{}", word[..1].to_uppercase(), &word[1..]),
                    (slash, word) => format!("{slash}{word}"),
                }),
        )
        .child(
            div()
                .flex_1()
                .text_size(rpx(12.5))
                .text_color(theme.muted_foreground)
                .child(command.about()),
        )
        .when(chosen, |d| {
            d.child(icon("icons/corner-down-left.svg", 12.0, theme.primary))
        })
}

/// Something that was picked, in front of what is typed.
fn pill(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(rpx(5.0))
        .h(rpx(24.0))
        .max_w(rpx(190.0))
        .px(rpx(7.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(theme.foreground.opacity(0.14))
        .bg(theme.foreground.opacity(0.06))
        .text_size(rpx(12.5))
}

fn row(
    index: usize,
    target: &Target,
    (picture, logo): (Option<Arc<Image>>, Option<Arc<Image>>),
    shortcut: Option<&Shortcut>,
    selected: usize,
    theme: &Theme,
    cx: &mut Context<'_, DestinationDialog>,
) -> impl IntoElement + use<> {
    let muted = theme.muted_foreground;
    let detail = detail(target, shortcut);
    let name = name(target, muted);
    let chosen = index == selected;
    line(index, selected, theme, cx)
        .child(lead(target, picture, theme))
        .child(name.min_w_0().flex_1())
        .children(logo.map(|logo| img(logo).flex_none().size(rpx(16.0)).rounded(px(2.0))))
        .child(
            div()
                .flex_none()
                .max_w(rpx(280.0))
                .truncate()
                .text_size(rpx(11.5))
                .text_color(muted)
                .child(detail),
        )
        .when(chosen, |d| {
            d.child(icon("icons/corner-down-left.svg", 12.0, theme.primary))
        })
}

/// The pictures that are in, by address.
type Pictures = HashMap<String, Option<Arc<Image>>>;

/// The square a picture goes in, there before the picture is.
fn framed(url: &str, side: f32, pictures: &Pictures, theme: &Theme) -> Div {
    let picture = pictures.get(url).cloned().flatten();
    div()
        .flex_none()
        .size(rpx(side))
        .rounded(px(2.0))
        .bg(theme.foreground.opacity(0.06))
        .children(picture.map(|one| img(one).size(rpx(side)).rounded(px(2.0))))
}

/// What a fitting is of: the ship, where and when it was lost, what it was worth, and
/// which of the fittings it is.
fn fit_head(fit: &Fit, nth: String, pictures: &Pictures, theme: &Theme) -> Div {
    let muted = theme.muted_foreground;
    let ship = div()
        .truncate()
        .font_family(HEADING)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(rpx(16.0))
        .child(fit.ship.clone());
    let lost = div()
        .truncate()
        .text_size(rpx(12.0))
        .text_color(muted)
        .child(match fit.ago(chrono::Utc::now().date_naive()) {
            // EVE's day, which the kill is dated in.
            Some(ago) => format!("{}  ·  {}  ·  {ago}", fit.system, fit.day),
            None => format!("{}  ·  {}", fit.system, fit.day),
        });
    let worth = div()
        .font_family(HEADING)
        .text_size(rpx(14.0))
        .text_color(theme.primary)
        .child(format!("{} ISK", fit.worth()));
    let nth = div().text_size(rpx(11.5)).text_color(muted).child(nth);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(rpx(12.0))
        .px(rpx(14.0))
        .py(rpx(8.0))
        .child(framed(&fit.picture(), 44.0, pictures, theme))
        .child(div().flex_1().min_w_0().child(ship).child(lost))
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .child(worth)
                .child(nth),
        )
}

/// What sat in one kind of slot, a line each.
fn rack(slot: Slot, modules: &[fits::Module], pictures: &Pictures, theme: &Theme) -> Div {
    let lines = modules.iter().map(|module| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(rpx(8.0))
            .h(rpx(MODULE_ROW))
            .px(rpx(14.0))
            .text_size(rpx(12.5))
            .child(framed(&module.picture(), 20.0, pictures, theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(module.name.clone()),
            )
            .when(module.count > 1, |d| {
                let count = format!("×{}", module.count);
                d.child(
                    div()
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(count),
                )
            })
    });
    div()
        .flex()
        .flex_col()
        .child(heading(slot.label(), theme))
        .children(lines)
}

const STEP: f32 = 28.0;

/// The way to a row, under it: one line for each run of gates and each hole, top down,
/// each with how it is flown and what the system it ends in is.
fn steps(
    legs: &[Leg],
    lines: Lines,
    pictures: &HashMap<String, Option<Arc<Image>>>,
    theme: &Theme,
) -> Vec<Div> {
    let muted = theme.muted_foreground;
    let last = legs.len().saturating_sub(1);
    legs.iter()
        .enumerate()
        .map(|(index, leg)| {
            let color = if leg.hole { theme.primary } else { muted };
            let how = match (lines == Lines::Jumps, leg.hole) {
                // Every jump on its own line: which one it is, and how it is made.
                (true, true) => format!("{}  hole", index + 1),
                (true, false) => format!("{}  gate", index + 1),
                (false, true) => "hole".to_string(),
                (false, false) => jumps(leg.jumps, "jump", "jumps"),
            };
            let system = leg.system.as_ref();
            let (class, class_color) = system.map_or(("?", muted), |system| {
                crate::theme::class_meta(system.wormhole_class_id, Some(system.security))
            });
            let name = system.map_or_else(|| format!("system {}", leg.to), |s| s.name.clone());
            let holder = system.and_then(|system| system.sovereignty.as_ref());
            let logo = holder.and_then(|holder| pictures.get(&holder.logo()).cloned().flatten());
            let place = match (holder, system) {
                (Some(holder), Some(system)) => format!("{}  ·  {}", holder.name(), system.region),
                (None, Some(system)) => system.region.clone(),
                (_, None) => String::new(),
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(rpx(8.0))
                .h(rpx(STEP))
                .pl(rpx(24.0))
                .pr(rpx(12.0))
                .bg(theme.primary.opacity(0.06))
                .when(index == last, |d| d.pb(rpx(4.0)))
                .text_size(rpx(12.5))
                // How it is flown, set against the line the steps hang on.
                .child(
                    div()
                        .flex_none()
                        .w(rpx(62.0))
                        .pl(rpx(10.0))
                        .h_full()
                        .flex()
                        .items_center()
                        .border_l_1()
                        .border_color(color.opacity(0.5))
                        .text_size(rpx(11.5))
                        .text_color(color)
                        .child(how),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(rpx(26.0))
                        .h(rpx(17.0))
                        .rounded(px(2.0))
                        .border_1()
                        .border_color(class_color.opacity(0.35))
                        .bg(class_color.opacity(0.12))
                        .font_family(HEADING)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rpx(10.0))
                        .text_color(class_color)
                        .child(class),
                )
                .children(
                    leg.alias
                        .clone()
                        .map(|alias| div().flex_none().text_color(theme.foreground).child(alias)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_color(if leg.alias.is_some() {
                            muted
                        } else {
                            theme.foreground.opacity(0.9)
                        })
                        .child(name),
                )
                .children(logo.map(|logo| img(logo).flex_none().size(rpx(14.0)).rounded(px(2.0))))
                .child(
                    div()
                        .flex_none()
                        .max_w(rpx(260.0))
                        .truncate()
                        .text_size(rpx(11.5))
                        .text_color(muted)
                        .child(place),
                )
        })
        .collect()
}

impl DestinationDialog {
    /// Every jump of the way to the selected row, in a list that scrolls when it is long.
    fn whole_way(&self, theme: &Theme) -> gpui_kit::AnyElement {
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

const PROMPT: &str =
    "Type a system, an alias, a station or a pilot, h for home, or zkill for zKillboard.";
const PLACEHOLDER: &str = "System, alias, station, pilot, or what you need nearby";

impl DestinationDialog {
    /// The line under the search when there is nothing to list, or something to add.
    fn status(&self, query: &str) -> Option<String> {
        if !self.suggested.is_empty() {
            return None;
        }
        if query.trim_start().starts_with(PREFIX) {
            let what = match self.board {
                Some(_) => "There is no such filter. A slash by itself lists them.",
                None => "There is no such command. A slash by itself lists them.",
            };
            return Some(what.into());
        }
        if let Some(board) = &self.board {
            return self.board_status(board).map(Into::into);
        }
        let typed = query.trim().chars().count();
        // Why "home" has nothing to offer, when it was asked for and has not.
        let no_home = match &self.home {
            _ if typed == 0 || !asks_home(query) => None,
            None => Some("Working out the way home…".to_string()),
            Some(WayHome::Stay(why)) => Some(why.clone()),
            Some(WayHome::Fly(_)) => None,
        };
        if no_home.is_some() {
            no_home
        } else if typed < 2 && self.hits.is_empty() {
            Some(PROMPT.to_string())
        } else if typed < 2 {
            None
        } else if self.hits.is_empty() && self.searching {
            // The same line as before the second letter, so nothing blinks while it looks.
            Some(PROMPT.to_string())
        } else if self.hits.is_empty() {
            Some("Nothing by that name.".to_string())
        } else {
            None
        }
    }

    /// The same while something is looked up on zKillboard.
    fn board_status(&self, board: &Board) -> Option<&'static str> {
        let part = self.asked_for.as_ref();
        if part.is_none_or(|part| part.name.chars().count() < 2) {
            return Some(board.prompt());
        }
        let line = if !self.hits.is_empty() {
            return None;
        } else if self.searching {
            "Looking…"
        } else if self.whole_names {
            "Nobody by that name. Type all of it, or grant Search on the website to find parts."
        } else if part.is_some_and(|part| part.kind.is_some_and(Kind::is_somebody)) {
            "Nobody by that name."
        } else {
            "Nothing by that name."
        };
        Some(line)
    }

    /// What was picked on zKillboard, and the name being typed in a pill of its own when it
    /// is of a kind.
    fn board_field(&self, board: &Board, theme: &Theme) -> Div {
        let label = |label: &'static str| {
            div()
                .flex_none()
                .font_family(HEADING)
                .text_size(rpx(11.0))
                .text_color(theme.muted_foreground)
                .child(label)
        };
        let logo = self.pictures.get(WRECK_ICON).cloned().flatten();
        // What is shown is fittings, once there are any to show.
        let shown = self.preview.as_ref();
        let fits = shown.is_some_and(|one| one.found.is_some()).then(|| {
            let icon = self.pictures.get(FITTING_ICON).cloned().flatten();
            pill(theme)
                .children(icon.map(|icon| img(icon).flex_none().size(rpx(16.0))))
                .child("Fits")
        });
        let pills = board.pills.iter().map(|one| match one {
            Pill::Only(only) => pill(theme).child(only.label()),
            Pill::Page(page) => {
                let picture = page.picture();
                let picture = picture.and_then(|(url, _)| self.pictures.get(&url).cloned());
                let picture = picture.flatten();
                pill(theme)
                    .child(label(page.kind.label()))
                    .children(picture.map(|one| img(one).flex_none().size(rpx(16.0))))
                    .child(div().min_w_0().truncate().child(page.name.clone()))
            }
        });
        let input = || {
            div()
                .flex_1()
                .child(Input::new(&self.input).appearance(false))
        };
        let field = match board.open {
            None => input().min_w(rpx(150.0)),
            Some(kind) => pill(theme)
                .flex_1()
                .min_w(rpx(200.0))
                .max_w(rpx(320.0))
                .border_color(theme.primary.opacity(0.6))
                .bg(theme.primary.opacity(0.08))
                .child(label(kind.label()))
                .child(input().min_w_0()),
        };
        div()
            .flex()
            .flex_1()
            .flex_wrap()
            .items_center()
            .gap(rpx(6.0))
            .min_w_0()
            .child(
                pill(theme)
                    .border_color(theme.primary.opacity(0.45))
                    .text_color(theme.primary)
                    .children(logo.map(|logo| img(logo).flex_none().size(rpx(14.0))))
                    .child("zKill"),
            )
            .children(pills)
            .children(fits)
            .child(field)
    }

    /// Whether an answer is on its way: what is shown is still what was there before.
    fn loading(&self) -> bool {
        let fits = self.preview.as_ref();
        self.searching || fits.is_some_and(|preview| preview.found.is_none())
    }

    /// The icon the search starts with, which breathes while an answer is on its way. That
    /// is all that says so: the list keeps what it had, and nothing moves.
    fn search_icon(&self, theme: &Theme) -> AnyElement {
        let icon = icon("icons/search.svg", 16.0, theme.primary);
        if !self.loading() {
            return icon.into_any_element();
        }
        let breath = Animation::new(Duration::from_millis(900))
            .repeat()
            .with_easing(pulsating_between(0.2, 1.0));
        div()
            .flex_none()
            .child(icon)
            .with_animation("destination-loading", breath, Styled::opacity)
            .into_any_element()
    }

    fn header(&self, theme: &Theme) -> Div {
        if let Some(board) = &self.board {
            return div()
                .flex()
                .flex_none()
                .items_center()
                .gap(rpx(8.0))
                .min_h(rpx(46.0))
                .py(rpx(8.0))
                .pl(rpx(14.0))
                .pr(rpx(12.0))
                .border_b_1()
                .border_color(theme.foreground.opacity(0.1))
                .child(self.search_icon(theme))
                .child(self.board_field(board, theme));
        }
        let more = self.pilots.len() > 1;
        let pilot = self.pilot().map_or_else(
            || div().child("Everyone online"),
            |pilot| {
                div()
                    .flex()
                    .items_center()
                    .gap(rpx(6.0))
                    .children(
                        pilot
                            .portrait
                            .clone()
                            .map(|portrait| img(portrait).size(rpx(20.0)).rounded(px(1.0))),
                    )
                    .child(pilot.name.clone())
                    .when(more, |d| d.child(keycap(theme).ml(rpx(2.0)).child("Tab")))
            },
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(rpx(8.0))
            .h(rpx(46.0))
            .pl(rpx(14.0))
            .pr(rpx(12.0))
            .border_b_1()
            .border_color(theme.foreground.opacity(0.1))
            .child(self.search_icon(theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.input).appearance(false)),
            )
            .child(
                pilot
                    .flex_none()
                    .font_family(HEADING)
                    .text_size(rpx(12.0))
                    .text_color(theme.muted_foreground),
            )
    }

    /// What the keys do on zKillboard and in the list of commands.
    fn board_footer(&self, theme: &Theme, query: &str) -> Div {
        let fg = theme.foreground.opacity(0.8);
        let key = |path| keycap(theme).child(icon(path, 11.0, fg));
        let typed = !query.trim().is_empty();
        let listed = !self.hits.is_empty() || !self.suggested.is_empty();
        let on_board = self.board.is_some();
        let whole = self.board.as_ref().is_some_and(|b| b.url().is_some());
        // What is listed is taken; with nothing more typed Enter goes on to the page.
        let enter = match (on_board, listed) {
            (_, true) => Some("Take"),
            (true, false) if !typed && whole => Some("Open"),
            _ => None,
        };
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
            .when(listed, |d| {
                let keys = vec![key("icons/arrow-up.svg"), key("icons/arrow-down.svg")];
                d.child(hint(keys, "Pick", theme))
            })
            .children(enter.map(|what| hint(vec![key("icons/corner-down-left.svg")], what, theme)))
            .when(on_board && listed, |d| {
                let keys = vec![
                    keycap(theme).child("Shift"),
                    key("icons/corner-down-left.svg"),
                ];
                d.child(hint(keys, "Take and open", theme))
            })
            .when(on_board && !listed, |d| {
                // One Alt for all of them: the line has no room for four.
                let letter = |letter: &'static str| vec![keycap(theme).child(letter)];
                let alt = vec![keycap(theme).child("Alt"), keycap(theme).child("L")];
                d.child(hint(alt, "Losses", theme))
                    .child(hint(letter("K"), "Kills", theme))
                    .child(hint(letter("S"), "Solo", theme))
                    .when(whole, |d| d.child(hint(letter("F"), "Fits", theme)))
            })
            .when(!typed && on_board, |d| {
                d.child(hint(vec![key("icons/delete.svg")], "Take back", theme))
            })
            .child(
                hint(vec![keycap(theme).child("Esc")], "Close", theme)
                    .ml_auto()
                    .flex_none(),
            )
    }

    /// The keys of the search. A waypoint and the way by gate have theirs said in the list
    /// under "More": the line has no room for every one.
    fn footer(theme: &Theme) -> Div {
        let fg = theme.foreground.opacity(0.8);
        let enter = || keycap(theme).child(icon("icons/corner-down-left.svg", 11.0, fg));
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
                vec![
                    keycap(theme).child(icon("icons/arrow-up.svg", 11.0, fg)),
                    keycap(theme).child(icon("icons/arrow-down.svg", 11.0, fg)),
                ],
                "Pick",
                theme,
            ))
            .child(hint(vec![enter()], "Set", theme))
            .child(hint(
                vec![keycap(theme).child("Shift"), enter()],
                "More",
                theme,
            ))
            .child(hint(
                vec![keycap(theme).child(icon("icons/arrow-right.svg", 11.0, fg))],
                "Route",
                theme,
            ))
            .child(hint(
                vec![keycap(theme).child("Ctrl"), keycap(theme).child(",")],
                "Settings",
                theme,
            ))
            .child(
                hint(vec![keycap(theme).child("Esc")], "Close", theme)
                    .ml_auto()
                    .flex_none(),
            )
    }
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
    /// What can be done with a row, listed in place of what was found.
    fn menu_rows(menu: &Menu, pictures: &Pictures, theme: &Theme) -> Vec<gpui_kit::AnyElement> {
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

    /// The route settings, listed in place of what was found.
    fn settings_rows(panel: &Panel, theme: &Theme) -> Vec<gpui_kit::AnyElement> {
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

    fn menu_footer(theme: &Theme) -> Div {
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

    fn settings_footer(theme: &Theme) -> Div {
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

impl DestinationDialog {
    /// What was found, or the commands there are, a line each.
    fn rows(&self, theme: &Theme, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let selected = self.selected;
        let hits = self.hits.clone();
        // A heading wherever the kind of row changes, so stations do not run on from systems.
        let mut rows = Vec::with_capacity(hits.len() + 4);
        // The words what is typed may be come first: they are few, and there at once.
        let slash = self.input.read(cx).value().trim_start().starts_with(PREFIX);
        let slash = if slash { "/" } else { "" };
        if !self.suggested.is_empty() {
            rows.push(heading("Commands", theme).into_any_element());
        }
        let commands = self.suggested.iter().enumerate();
        rows.extend(commands.map(|(index, command)| {
            let icon = match command {
                Command::Fits => Some(FITTING_ICON),
                Command::Zkill => Some(WRECK_ICON),
                Command::Kind(_) | Command::Only(_) => None,
            };
            let icon = icon.and_then(|url| self.pictures.get(url).cloned().flatten());
            command_row(index, (*command, slash), icon, selected, theme, cx).into_any_element()
        }));
        let words = self.suggested.len();
        let mut section = None;
        for (index, target) in hits.iter().enumerate() {
            if target.section() != section {
                section = target.section();
                if let Some(label) = &section {
                    // A line over every heading but the one the list starts with.
                    let heading = heading(label, theme).when(index + words > 0, |d| {
                        d.mt(rpx(4.0))
                            .border_t_1()
                            .border_color(theme.foreground.opacity(0.08))
                    });
                    rows.push(heading.into_any_element());
                }
            }
            let fetched = |picture: Option<(String, ImageFormat)>| {
                picture.and_then(|(url, _)| self.pictures.get(&url).cloned().flatten())
            };
            let pictures = (fetched(target.picture()), fetched(target.logo()));
            let shortcut = self.shortcut(index);
            let at = index + words;
            rows.push(row(at, target, pictures, shortcut, selected, theme, cx).into_any_element());
            if at != selected {
                continue;
            }
            match (self.expanded, shortcut) {
                (Spelled::Stops, Some(shortcut)) => {
                    let steps = steps(&shortcut.legs, Lines::Stretches, &self.pictures, theme);
                    rows.extend(steps.into_iter().map(IntoElement::into_any_element));
                }
                (Spelled::Full, _) => rows.push(self.whole_way(theme).into_any_element()),
                _ => {}
            }
        }
        rows
    }

    /// The fitting that is looked at: the ship and where it died, then what sat in each
    /// kind of slot, in two columns.
    fn preview_rows(&self, preview: &Preview, theme: &Theme) -> Vec<AnyElement> {
        let note = |text: String| {
            div()
                .flex()
                .items_center()
                .h(rpx(ROW))
                .px(rpx(14.0))
                .text_size(rpx(12.5))
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        let fits = match &preview.found {
            None => return Vec::new(),
            Some(Err(why)) => return vec![note(format!("zKillboard gave no answer: {why}"))],
            Some(Ok(fits)) => fits,
        };
        let Some(fit) = fits.get(preview.at) else {
            return vec![note("Nothing with a fitting was lost here.".into())];
        };
        let nth = format!("{} of {}", preview.at + 1, fits.len());
        // What does the work on the left, what holds it together on the right.
        let left = |slot: &Slot| matches!(slot, Slot::High | Slot::Mid | Slot::Drones);
        let column =
            |on_left: bool| {
                let racks = fit.racks.iter().filter(|(slot, _)| left(slot) == on_left);
                div().flex().flex_col().flex_1().min_w_0().children(
                    racks.map(|(slot, modules)| rack(*slot, modules, &self.pictures, theme)),
                )
            };
        let racks = div()
            .flex()
            .flex_none()
            .items_start()
            .pb(rpx(6.0))
            .border_t_1()
            .border_color(theme.foreground.opacity(0.08))
            .child(column(true))
            .child(column(false));
        vec![
            fit_head(fit, nth, &self.pictures, theme).into_any_element(),
            racks.into_any_element(),
        ]
    }

    /// What the keys do while fittings are looked through.
    fn preview_footer(copy: &'static str, theme: &Theme) -> Div {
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
            .child(hint(vec![keycap(theme).child("Tab")], "Next", theme))
            .child(hint(
                vec![keycap(theme).child("Shift"), keycap(theme).child("Tab")],
                "Previous",
                theme,
            ))
            .child(hint(
                vec![key("icons/corner-down-left.svg")],
                "Open the kill",
                theme,
            ))
            .child(hint(vec![keycap(theme).child("C")], copy, theme))
            .child(
                hint(vec![keycap(theme).child("Esc")], "Back", theme)
                    .ml_auto()
                    .flex_none(),
            )
    }
}

impl Render for DestinationDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.dismiss {
            window.remove_window();
        }
        let theme = cx.theme().clone();
        let query = self.input.read(cx).value().to_string();
        let status = self.status(&query);
        let rows = self.rows(&theme, cx);
        // As the window was sized when it was opened.
        let scale = f32::from(cx.theme().font_size) / crate::ui::BASE_FONT;
        // The settings take the place of what was found while they are listed.
        let listing = self.settings.as_ref();
        let (rows, status, footer) = match listing {
            Some(panel) => (
                Self::settings_rows(panel, &theme),
                None,
                Self::settings_footer(&theme),
            ),
            None if self.menu.is_some() => {
                let rows = self.menu.as_ref();
                let rows = rows.map(|menu| Self::menu_rows(menu, &self.pictures, &theme));
                (rows.unwrap_or_default(), None, Self::menu_footer(&theme))
            }
            // Until the fittings are in, the page they are of stays as it was.
            None if self.preview.as_ref().is_some_and(|one| one.found.is_some()) => {
                let rows = self
                    .preview
                    .as_ref()
                    .map(|one| self.preview_rows(one, &theme));
                let copied = self
                    .preview
                    .as_ref()
                    .is_some_and(|one| one.copied == Some(one.at));
                let copy = if copied { "Copied" } else { "Copy as EFT" };
                (
                    rows.unwrap_or_default(),
                    None,
                    Self::preview_footer(copy, &theme),
                )
            }
            None if self.board.is_some() || query.starts_with(PREFIX) => {
                (rows, status, self.board_footer(&theme, &query))
            }
            None => (rows, status, Self::footer(&theme)),
        };
        let panel = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .border_1()
            .border_color(theme.primary.opacity(0.45))
            .shadow_lg()
            .text_color(theme.foreground)
            .font_family(crate::theme::UI)
            // A click on the panel is not one beside it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(crate::ui::top_line(&theme))
            .child(self.header(&theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .py(rpx(4.0))
                    .children(rows)
                    .children(status.map(|status| {
                        div()
                            .flex()
                            .items_center()
                            .h(rpx(ROW))
                            .px(rpx(14.0))
                            .text_size(rpx(12.5))
                            .text_color(theme.muted_foreground)
                            .child(status)
                    })),
            )
            .child(footer);
        // The window is as tall as the longest list and see-through; the panel is as tall
        // as what it lists. A click beside it closes, as Esc does.
        div()
            .size_full()
            // The window is centred, and taller than a plain list by the room for a way
            // spelled out: half of that above keeps the search where it would sit without.
            .pt(px((HEIGHT - LIST_HEIGHT) / 2.0 * scale))
            .capture_key_down(cx.listener(Self::key))
            .capture_action(cx.listener(|this, _: &MoveRight, _, cx| this.spell_out(cx)))
            .capture_action(cx.listener(|this, _: &MoveLeft, _, cx| this.put_away(cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close(None, window, cx)),
            )
            .child(panel)
    }
}

/// What the dialog searches when it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    /// Somewhere to fly to.
    Places,
    /// zKillboard, as `/zkill` would have it.
    Zkill,
}

/// What the dialog is opened with.
pub(crate) struct Opening {
    pub client: Client,
    /// The map whose pilots can be flown to.
    pub map_id: Option<i64>,
    /// Whose autopilot it is for: the first, and Tab goes on to the others.
    pub pilots: Vec<Pilot>,
    pub find_home: FindHome,
    pub start: Start,
    /// Hears how it was closed.
    pub done: Done,
}

/// The same, held so that whichever window opens can take it.
type Parts = std::rc::Rc<std::cell::RefCell<Option<Opening>>>;

/// Open the dialog.
pub(crate) fn open(opening: Opening, cx: &mut App) -> anyhow::Result<AnyWindowHandle> {
    // Grown with the text size set for the main window.
    let scale = f32::from(cx.theme().font_size) / crate::ui::BASE_FONT;
    let size = size(px(WIDTH * scale), px(HEIGHT * scale));
    let display = cx.primary_display().map_or_else(
        || {
            Bounds::new(
                point(px(0.0), px(0.0)),
                gpui_kit::size(px(1920.0), px(1080.0)),
            )
        },
        |d| d.bounds(),
    );
    let options = |kind| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered_at(
            display.center(),
            size,
        ))),
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        focus: true,
        kind,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        app_id: Some("wormholesystems-destination".into()),
        ..Default::default()
    };
    // Opened with GPUI's own `open_window`, as the overlay's popups are: the kit's root
    // paints the whole window, and this one is see-through around its panel.
    // Only one of the two windows below is ever built, but each wants the parts for itself.
    let parts = std::rc::Rc::new(std::cell::RefCell::new(Some(opening)));
    let build = |parts: Parts| {
        move |window: &mut Window, cx: &mut App| {
            let opening = parts.borrow_mut().take().expect("built once");
            cx.new(|cx| DestinationDialog::new(opening, window, cx))
        }
    };

    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        use gpui_kit::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
        let layer = WindowKind::LayerShell(LayerShellOptions {
            namespace: "wormholesystems-destination".into(),
            layer: Layer::Overlay,
            // No edge: the compositor centres it.
            anchor: Anchor::empty(),
            exclusive_zone: None,
            exclusive_edge: None,
            margin: None,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
        });
        if let Ok(handle) = cx.open_window(options(layer), build(std::rc::Rc::clone(&parts))) {
            return Ok(handle.into());
        }
    }

    let handle = cx.open_window(options(WindowKind::PopUp), build(parts))?;
    Ok(handle.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(id: i64, name: &str) -> SystemHit {
        SystemHit {
            id,
            name: name.into(),
            security: 0.9,
            wormhole_class_id: None,
            region: "The Forge".into(),
            sovereignty: None,
        }
    }

    fn station(id: i64, name: &str) -> StationHit {
        StationHit {
            id,
            name: name.into(),
            type_id: Some(1529),
            solar_system_id: Some(1),
            is_trade_hub: false,
            system_name: "Jita".into(),
            security: 0.9,
        }
    }

    fn pilot(name: &str, system_id: i64) -> PilotHit {
        PilotHit {
            character_id: 1,
            name: name.into(),
            ticker: "TEST".into(),
            system: system(system_id, "Amarr"),
            docked_at: None,
        }
    }

    fn mapped(id: i64, alias: &str) -> Mapped {
        Mapped {
            alias: Some(alias.into()),
            system: system(id, "J100001"),
            way: Some(Entrance {
                solar_system_id: 7,
                name: "Urlen".into(),
                home: "J100001".into(),
                home_id: id,
                gates: 2,
                holes: 1,
            }),
            from_here: None,
        }
    }

    #[test]
    fn lists_each_kind_in_its_place_and_cuts_each() {
        let hits = listed(Found {
            systems: (0..20).map(|i| system(i, "Sys")).collect(),
            mapped: (30..40).map(|i| mapped(i, "C3a")).collect(),
            near: (40..50).map(|i| near(i, None)).collect(),
            pilots: (50..60).map(|i| pilot("Pilot", i)).collect(),
            stations: (100..120).map(|i| station(i, "Station")).collect(),
        });
        assert_eq!(hits.len(), SYSTEMS + MAPPED + NEAR + PILOTS + STATIONS);
        assert!(matches!(hits[SYSTEMS - 1], Target::System(_)));
        assert!(matches!(hits[SYSTEMS], Target::Mapped(_)));
        assert!(matches!(hits[SYSTEMS + MAPPED], Target::Near(_)));
        assert_eq!(hits[SYSTEMS + MAPPED + NEAR].id(), 50);
        assert_eq!(hits[SYSTEMS + MAPPED + NEAR + PILOTS].id(), 100);
    }

    #[test]
    fn what_was_asked_for_by_what_it_is_comes_first() {
        let mut asked = near(40, None);
        asked.leads = true;
        let hits = listed(Found {
            systems: vec![system(1, "Sys")],
            near: vec![asked],
            ..Found::default()
        });
        assert!(matches!(hits[0], Target::Near(_)));
    }

    fn near(id: i64, station: Option<i64>) -> Near {
        Near {
            label: "Repair Facilities".into(),
            leads: false,
            system: system(id, "Urlen"),
            station: station.map(|id| crate::near::StationRef {
                id,
                name: "Urlen II - Repair".into(),
                solar_system_id: 7,
            }),
            more: 0,
            way: Some(Entrance {
                solar_system_id: id,
                name: "Urlen".into(),
                home: "Urlen".into(),
                home_id: id,
                gates: 2,
                holes: 0,
            }),
            from_here: None,
        }
    }

    /// Whatever kind of place a row is, the way there can be spelled out to its system.
    #[test]
    fn every_place_ends_in_a_system_the_way_is_spelled_out_to() {
        assert_eq!(Target::System(system(5, "Jita")).ends_in(), Some(5));
        assert_eq!(Target::Mapped(mapped(9, "Home")).ends_in(), Some(9));
        // Not the system the autopilot is pointed at, where the gates end.
        assert_eq!(Target::Near(near(7, Some(60))).ends_in(), Some(7));
        let Some(way) = mapped(9, "Home").way else {
            panic!("has a way");
        };
        assert_eq!(Target::Home(way).ends_in(), Some(9));
    }

    #[test]
    fn a_place_can_be_flown_to_and_looked_up_with_all_it_is_part_of() {
        let acts = Act::listed(&Target::System(system(30_000_142, "Jita")));
        let labels: Vec<String> = acts.iter().map(Act::label).collect();
        assert_eq!(
            labels,
            [
                "Set destination",
                "Add waypoint",
                "Set destination for everyone online",
                "Set destination by gate only",
                "zKillboard  ·  System",
                "zKillboard  ·  Constellation",
                "zKillboard  ·  Region",
                "Dotlan  ·  System",
                "Dotlan  ·  Region map",
                "Dotlan  ·  Jump range",
            ]
        );
        let page = |site, of: &str, url: &str| Act::Page(site, of.into(), url.into());
        let zkill = "https://zkillboard.com/system/30000142/";
        assert_eq!(acts[4], page(Site::Zkill, "System", zkill));
        // Behind a wormhole nothing jumps, and Anoik knows what is there.
        let hole = Act::listed(&Target::System(system(31_000_005, "J100001")));
        let anoik = "https://anoik.is/systems/J100001";
        assert_eq!(hole.last(), Some(&page(Site::Anoik, "System", anoik)));
        // Dotlan spells a name with underscores.
        let acts = Act::listed(&Target::System(system(30_002_086, "New Caldari")));
        let dotlan = "https://evemaps.dotlan.net/system/New_Caldari";
        assert_eq!(acts[7], page(Site::Dotlan, "System", dotlan));
    }

    #[test]
    fn the_nearest_is_flown_to_by_station_unless_holes_lie_between() {
        let by_gate = Target::Near(near(7, Some(60)));
        assert_eq!((by_gate.id(), by_gate.name()), (60, "Urlen II - Repair"));
        assert_eq!(detail(&by_gate, None), "2 jumps");
        let mut down_a_hole = near(7, Some(60));
        down_a_hole.way = Some(Entrance {
            solar_system_id: 3,
            name: "Perimeter".into(),
            home: "Urlen".into(),
            home_id: 7,
            gates: 1,
            holes: 2,
        });
        let down_a_hole = Target::Near(down_a_hole);
        assert_eq!((down_a_hole.id(), down_a_hole.name()), (3, "Perimeter"));
        let mut here = near(7, None);
        here.way = None;
        assert_eq!(detail(&Target::Near(here), None), "Here");
    }

    #[test]
    fn a_mapped_system_is_flown_to_where_the_gates_end() {
        let target = Target::Mapped(mapped(31, "C3a"));
        assert_eq!(target.id(), 7);
        assert_eq!(target.name(), "Urlen");
        let no_way = Target::Mapped(Mapped {
            way: None,
            ..mapped(31, "C3a")
        });
        assert_eq!(no_way.id(), 31);
    }

    #[test]
    fn a_pilot_is_found_by_any_part_of_the_name_and_leads_to_their_system() {
        let on_map = [
            pilot("Anna Bell", 1),
            pilot("Bella Donna", 2),
            pilot("Carl", 3),
        ];
        let found = pilots_named(&on_map, "bel", None);
        let names: Vec<_> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Bella Donna", "Anna Bell"]);
        assert_eq!(Target::Pilot(found[0].clone()).id(), 2);
        assert_eq!(Target::Pilot(found[0].clone()).name(), "Amarr");
    }

    #[test]
    fn nobody_is_offered_the_way_to_themselves() {
        let on_map = [pilot("Anna Bell", 1), pilot("Bella Donna", 2)];
        let found = pilots_named(&on_map, "bel", Some("bella donna"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Anna Bell");
    }

    #[test]
    fn the_selection_goes_round_at_either_end() {
        assert_eq!(stepped(0, 1, 3), 1);
        assert_eq!(stepped(2, 1, 3), 0);
        assert_eq!(stepped(0, -1, 3), 2);
        assert_eq!(stepped(0, 1, 0), 0);
        assert_eq!(stepped(5, -1, 0), 0);
    }
}

#[cfg(test)]
#[path = "destination_ui_tests.rs"]
mod ui_tests;
