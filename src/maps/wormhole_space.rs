//! Wormhole space as a catalogue: finding J-space systems by what they are (class, statics,
//! effect, threat), and the wormhole types with everything known about each.
//!
//! Reference data and the killmail analysis; a search can look at what one map calls its
//! systems as well.

use std::collections::HashMap;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::celestials::AU;
use super::error::{MapError, Result};
use super::view::{SystemSearchResult, systems_for};
use super::{ThreatLevel, text_enum};

text_enum! {
    /// How dangerous a wormhole system has to be at least. A system nobody fights in has no
    /// level to ask for.
    pub enum ThreatFilter {
        High => "high",
        Critical => "critical",
    }
}

/// What a wormhole system has to be. Everything given has to hold.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[ts(export)]
pub struct WormholeSystemQuery {
    /// Part of the system's name, or with `map_id` of its alias or occupier there.
    #[serde(default)]
    #[ts(optional)]
    pub q: Option<String>,
    /// The map whose aliases (on this tab) and occupiers `q` looks at too. Member+.
    #[serde(default)]
    #[ts(optional)]
    pub map_id: Option<i64>,
    /// Comma-separated wormhole class ids; the system is one of them.
    #[serde(default)]
    #[ts(optional)]
    pub classes: Option<String>,
    /// Comma-separated statics the system has all of, each a wormhole code (`H296`) or the id
    /// of the class it leads to (`5`, or `7`, `8` and `9` for high, low and null).
    #[serde(default)]
    #[ts(optional)]
    pub statics: Option<String>,
    /// The system's effect by name (`Pulsar`), or `none` for a system without one.
    #[serde(default)]
    #[ts(optional)]
    pub effect: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub shattered: Option<bool>,
    /// The least threat level; `high` includes critical.
    #[serde(default)]
    #[param(inline)]
    #[ts(optional)]
    pub threat: Option<ThreatFilter>,
    /// How many systems to return, 50 unless asked for more (at most 200).
    #[serde(default)]
    #[ts(optional)]
    pub limit: Option<i64>,
    /// How many systems to skip, for reading the next page.
    #[serde(default)]
    #[ts(optional)]
    pub offset: Option<i64>,
}

/// A wormhole system in the catalogue.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct WormholeSystem {
    pub system: SystemSearchResult,
    pub is_shattered: bool,
    pub threat_level: ThreatLevel,
    pub planets: i64,
    pub moons: i64,
    /// Twice the distance of the outermost planet from the star, in AU. `None` without planets.
    pub diameter_au: Option<f64>,
}

/// One page of the systems that match, and how many there are in all.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct WormholeSystemPage {
    pub total: i64,
    pub systems: Vec<WormholeSystem>,
}

/// The wormhole systems that match, by class and then name. Abyssal pockets share the class
/// numbering but no hole leads there, so they are left out. With a `map_id` the caller
/// settles that the reader is a member of it.
pub async fn find_systems(db: &PgPool, query: &WormholeSystemQuery) -> Result<WormholeSystemPage> {
    let term = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let classes: Vec<i32> = numbers(query.classes.as_deref(), "a wormhole class id")?;
    let (static_classes, static_codes) = wanted_statics(query.statics.as_deref());
    let effect = query.effect.as_deref().filter(|e| !e.is_empty());
    let threats: Option<Vec<ThreatLevel>> = query.threat.map(|least| match least {
        ThreatFilter::High => vec![ThreatLevel::High, ThreatLevel::Critical],
        ThreatFilter::Critical => vec![ThreatLevel::Critical],
    });
    let threats: Option<Vec<String>> =
        threats.map(|levels| levels.iter().map(|l| l.as_str().to_owned()).collect());

    // The total rides on a row of its own, so a page past the end still says how many.
    let rows = sqlx::query!(
        r#"with matched as (
               select ws.solar_system_id, ws.wormhole_class_id, ws.is_shattered,
                      ws.threat_level, s.name
               from wormhole_systems ws
               join solar_systems s on s.id = ws.solar_system_id
               left join map_systems d
                 on d.map_id = map_root($10) and d.solar_system_id = ws.solar_system_id
               left join map_solar_systems p
                 on p.map_id = $10 and p.solar_system_id = ws.solar_system_id
               where ws.wormhole_class_id not between 19 and 23
                 and ($1::text is null or s.name ilike '%' || $1 || '%'
                      or p.alias ilike '%' || $1 || '%'
                      or d.occupying_group ilike '%' || $1 || '%')
                 and (cardinality($2::int[]) = 0 or ws.wormhole_class_id = any($2))
                 and not exists (
                     select 1 from unnest($3::int[]) wanted
                     where not exists (
                         select 1 from wormhole_system_statics st
                         join wormhole_types t on t.code = st.wormhole_code
                         where st.solar_system_id = ws.solar_system_id and t.dest_class = wanted))
                 and not exists (
                     select 1 from unnest($4::text[]) wanted
                     where not exists (
                         select 1 from wormhole_system_statics st
                         where st.solar_system_id = ws.solar_system_id
                           and st.wormhole_code = wanted))
                 and ($5::text is null or coalesce(ws.effect_name, 'none') = $5)
                 and ($6::boolean is null or ws.is_shattered = $6)
                 and ($7::text[] is null or ws.threat_level::text = any($7))
           ),
           page as (
               select * from matched
               order by wormhole_class_id, name limit $8 offset $9
           )
           select (select count(*) from matched) as "total!",
                  p.solar_system_id as "id?", p.is_shattered as "is_shattered?",
                  p.threat_level as "threat_level?: ThreatLevel",
                  coalesce(l.planets, 0) as "planets!", l.reach as "reach?",
                  (select count(*) from moons m
                   join planets mp on mp.id = m.planet_id
                   where mp.solar_system_id = p.solar_system_id) as "moons!"
           from (select 1) one
           left join page p on true
           left join lateral (
               select count(*) as planets,
                      max(sqrt(pl.pos_x ^ 2 + pl.pos_y ^ 2 + pl.pos_z ^ 2)) as reach
               from planets pl where pl.solar_system_id = p.solar_system_id) l on true
           order by p.wormhole_class_id, p.name"#,
        term,
        &classes,
        &static_classes,
        &static_codes,
        effect,
        query.shattered,
        threats.as_deref(),
        query.limit.unwrap_or(50).clamp(1, 200),
        query.offset.unwrap_or(0).max(0),
        query.map_id,
    )
    .fetch_all(db)
    .await?;

    let total = rows.first().map_or(0, |r| r.total);
    let ids: Vec<i64> = rows.iter().filter_map(|r| r.id).collect();
    let mut systems: HashMap<i64, SystemSearchResult> = systems_for(db, &ids)
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    Ok(WormholeSystemPage {
        total,
        systems: rows
            .into_iter()
            .filter_map(|r| {
                Some(WormholeSystem {
                    system: systems.remove(&r.id?)?,
                    is_shattered: r.is_shattered.unwrap_or_default(),
                    threat_level: r.threat_level.unwrap_or(ThreatLevel::Unknown),
                    planets: r.planets,
                    moons: r.moons,
                    diameter_au: r.reach.map(|metres| 2.0 * metres / AU),
                })
            })
            .collect(),
    })
}

/// The statics asked for, split into the classes they lead to and wormhole codes.
fn wanted_statics(statics: Option<&str>) -> (Vec<i32>, Vec<String>) {
    let mut classes: Vec<i32> = Vec::new();
    let mut codes: Vec<String> = Vec::new();
    for wanted in list(statics) {
        match wanted.parse() {
            Ok(class) => classes.push(class),
            Err(_) => codes.push(wanted.to_uppercase()),
        }
    }
    (classes, codes)
}

/// The entries of a comma-separated parameter, without the blanks.
fn list(value: Option<&str>) -> impl Iterator<Item = &str> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// A comma-separated parameter of numbers; `what` names one in the refusal of anything else.
pub(super) fn numbers<T: FromStr>(value: Option<&str>, what: &str) -> Result<Vec<T>> {
    list(value)
        .map(|n| {
            n.parse()
                .map_err(|_| MapError::Validation(format!("`{n}` is not {what}")))
        })
        .collect()
}

/// A wormhole type with everything the catalogue knows about it.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct WormholeTypeInfo {
    pub code: String,
    /// The class it leads to; `None` for `K162`, which says nothing about its other side.
    pub dest_class: Option<i32>,
    /// The classes it spawns in.
    pub source_classes: Vec<i32>,
    /// Total mass the hole can pass before collapsing, kg.
    pub total_mass: Option<i64>,
    /// Max mass of a single ship per jump, kg.
    pub max_jump_mass: Option<i64>,
    /// Mass the hole regains over time, kg.
    pub mass_regen: Option<i64>,
    pub lifetime_hours: Option<f64>,
    /// Scan signature strength in percent (higher = easier to scan).
    pub signature_strength: Option<f64>,
    /// How many systems have it as a static. Zero means it is never one.
    pub static_systems: i64,
}

/// Every wormhole type, by code.
pub async fn wormhole_types(db: &PgPool) -> Result<Vec<WormholeTypeInfo>> {
    Ok(sqlx::query_as!(
        WormholeTypeInfo,
        r#"select t.code, t.dest_class, t.total_mass, t.max_mass_per_jump as max_jump_mass,
                  t.mass_regen, t.lifetime_hours, t.signature_strength,
                  array(select src.wormhole_class_id from wormhole_type_sources src
                        where src.wormhole_code = t.code
                        order by src.wormhole_class_id) as "source_classes!",
                  (select count(*) from wormhole_system_statics st
                   where st.wormhole_code = t.code) as "static_systems!"
           from wormhole_types t
           order by t.code"#,
    )
    .fetch_all(db)
    .await?)
}
