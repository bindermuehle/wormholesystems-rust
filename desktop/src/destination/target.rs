//! What the search finds and what picking it means: a row of the list, the place it is, and
//! which rows are listed for what was typed, in which order.

use gpui_kit::ImageFormat;

use crate::api::{PilotHit, StationHit, SystemHit};
use crate::home::{Entrance, Mapped, Near};
use crate::killboard::Page;

/// How many of each kind are listed: what fits without scrolling.
const SYSTEMS: usize = 4;

const MAPPED: usize = 3;

const PILOTS: usize = 3;

pub(super) const NEAR: usize = 3;

const STATIONS: usize = 4;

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
    pub(super) fn page(&self) -> Option<&Page> {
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

/// How a hit was picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Picked {
    /// Enter, or a click: the destination of the character the dialog is on.
    One,
    /// The destination of everyone online.
    Everyone,
    /// Ctrl+Enter: one more stop on that character's route.
    Waypoint,
    /// Alt+Enter: straight there by gate, whatever shortcut the map has.
    Direct,
}

/// The system a row is in the end, as the websites ask for it.
pub(super) struct Place {
    pub(super) id: i64,
    pub(super) name: String,
    /// Where the row says: Dotlan draws a region by its name.
    pub(super) region: Option<String>,
    pub(super) wormhole: bool,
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

/// Of the systems the map calls like `typed`, those whose alias starts with it, the one
/// called exactly that first. What a single letter finds: by name it would be half the map.
pub(super) fn by_alias(mapped: Vec<Mapped>, typed: &str) -> Vec<Mapped> {
    let typed = typed.to_lowercase();
    let alias = |one: &Mapped| one.alias.as_deref().unwrap_or_default().to_lowercase();
    let mut found: Vec<Mapped> = mapped
        .into_iter()
        .filter(|one| alias(one).starts_with(&typed))
        .collect();
    found.sort_by_key(|one| alias(one) != typed);
    found
}

/// Whether what is typed asks for the way home: `h`, `home`, or nothing yet, when home is
/// the one thing there is to offer.
pub(super) fn asks_home(query: &str) -> bool {
    "home".starts_with(&query.trim().to_lowercase())
}

impl Target {
    /// The picture a row starts with, at CCP's image server: a station's type, a pilot's
    /// face. None for a system, which has its class instead.
    pub(super) fn picture(&self) -> Option<(String, ImageFormat)> {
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
    pub(super) fn system_id(&self) -> Option<i64> {
        match self {
            Target::System(system) => Some(system.id),
            Target::Station(station) => station.solar_system_id,
            Target::Pilot(pilot) => Some(pilot.system.id),
            Target::Mapped(_) | Target::Near(_) | Target::Home(_) | Target::Killboard(_) => None,
        }
    }

    /// The system a row is in the end, which every jump of the way there can be spelled
    /// out to: whatever kind of place it is, and however it was found.
    pub(super) fn ends_in(&self) -> Option<i64> {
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
    pub(super) fn place(&self) -> Option<Place> {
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
    pub(super) fn logo(&self) -> Option<(String, ImageFormat)> {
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
    pub(super) fn section(&self) -> Option<String> {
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

/// What a search found, before it is cut to what the list has room for.
#[derive(Debug, Default)]
pub(super) struct Found {
    pub(super) systems: Vec<SystemHit>,
    pub(super) mapped: Vec<Mapped>,
    pub(super) near: Vec<Near>,
    pub(super) pilots: Vec<PilotHit>,
    pub(super) stations: Vec<StationHit>,
}

/// Systems first, then the map's own, then the nearest of what was asked for, then pilots,
/// then stations; the nearest before them all when it was asked for by what it is. Each cut to what the
/// list has room for.
pub(super) fn listed(found: Found) -> Vec<Target> {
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
pub(super) fn pilots_named(
    pilots: &[PilotHit],
    query: &str,
    flying: Option<&str>,
) -> Vec<PilotHit> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destination::menu::{Act, Site};
    use crate::destination::stepped;
    use crate::destination::view::detail;
    use crate::home::Entrance;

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
