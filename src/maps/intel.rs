//! Everything a map has written down about solar systems, as one searchable list. Intel
//! outlasts the node it was written on, so this is where what is known about a system that
//! left the chain weeks ago is found again.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::error::Result;
use super::solar_system::NotesStamp;
use super::view::{Callout, SystemSearchResult, systems_for};
use super::wormhole_space::numbers;
use super::{SystemStatus, text_enum};

text_enum! {
    /// A kind of intel a system can carry.
    pub enum IntelKind {
        Notes => "notes",
        Occupier => "occupier",
        Callout => "callout",
        Status => "status",
    }
}

/// Which of a map's intel to list.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[ts(export)]
pub struct IntelQuery {
    /// Only systems whose name, alias, occupier, callout or notes contain this.
    #[serde(default)]
    #[ts(optional)]
    pub q: Option<String>,
    /// Only systems that carry this kind of intel.
    #[serde(default)]
    #[param(inline)]
    #[ts(optional)]
    pub kind: Option<IntelKind>,
    /// Comma-separated solar system ids; only these.
    #[serde(default)]
    #[ts(optional)]
    pub solar_system_ids: Option<String>,
    /// How many systems to return, 50 unless asked for more (at most 200).
    #[serde(default)]
    #[ts(optional)]
    pub limit: Option<i64>,
    /// How many systems to skip, for reading the next page.
    #[serde(default)]
    #[ts(optional)]
    pub offset: Option<i64>,
}

/// What a map knows about one solar system, on the map or not.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SystemIntel {
    pub system: SystemSearchResult,
    /// Its node on this tab, when it has one.
    pub map_solar_system_id: Option<i64>,
    pub alias: Option<String>,
    pub status: SystemStatus,
    pub occupying_group: Option<String>,
    pub callout: Option<Callout>,
    pub notes: Option<String>,
    /// The last time the notes were written or changed, and by whom.
    pub notes_edited: Option<NotesStamp>,
    /// When any of it last changed.
    pub updated_at: DateTime<Utc>,
}

/// One page of a map's intel, and how many systems match in all.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct IntelPage {
    pub total: i64,
    pub systems: Vec<SystemIntel>,
}

/// The systems a map holds intel on, latest change first. `map_id` is the tab being looked
/// at, which decides what counts as placed; the intel itself is the whole map's. The notes
/// are in here, so the caller settles that the reader is a member.
pub async fn list_intel(db: &PgPool, map_id: i64, query: &IntelQuery) -> Result<IntelPage> {
    let term = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let ids = query
        .solar_system_ids
        .as_deref()
        .map(|ids| numbers::<i64>(Some(ids), "a solar system id"))
        .transpose()?;
    let rows = sqlx::query!(
        r#"with matched as (
               select d.solar_system_id, d.status, d.occupying_group, d.notes, d.updated_at,
                      coalesce(d.notes_updated_at, d.notes_created_at) as notes_at,
                      coalesce(d.notes_updated_by, d.notes_created_by) as notes_by,
                      co.text as callout, co.set_at, co.set_by, co.expires_at,
                      p.id as placement_id, p.alias
               from map_systems d
               join solar_systems s on s.id = d.solar_system_id
               left join map_system_callouts co
                 on co.map_id = d.map_id and co.solar_system_id = d.solar_system_id
               left join map_solar_systems p
                 on p.map_id = $1 and p.solar_system_id = d.solar_system_id
               where d.map_id = map_root($1)
                 and case $3::text
                         when 'notes' then coalesce(d.notes, '') <> ''
                         when 'occupier' then coalesce(d.occupying_group, '') <> ''
                         when 'callout' then co.text is not null
                         when 'status' then d.status <> 'unknown'
                         else coalesce(d.notes, '') <> '' or coalesce(d.occupying_group, '') <> ''
                              or co.text is not null or d.status <> 'unknown'
                     end
                 and ($2::text is null or s.name ilike '%' || $2 || '%'
                      or p.alias ilike '%' || $2 || '%'
                      or d.occupying_group ilike '%' || $2 || '%'
                      or co.text ilike '%' || $2 || '%' or d.notes ilike '%' || $2 || '%')
                 and ($4::bigint[] is null or d.solar_system_id = any($4))
           ),
           page as (
               select * from matched
               order by updated_at desc, solar_system_id limit $5 offset $6
           )
           select (select count(*) from matched) as "total!",
                  p.solar_system_id as "id?", p.status as "status?: SystemStatus",
                  p.occupying_group as "occupying_group?", p.notes as "notes?",
                  p.updated_at as "updated_at?", p.notes_at as "notes_at?",
                  ch.id as "notes_by_id?", ch.name as "notes_by?",
                  p.callout as "callout?", p.set_at as "set_at?", p.set_by as "set_by?",
                  p.expires_at as "expires_at?", p.placement_id as "placement_id?",
                  p.alias as "alias?"
           from (select 1) one
           left join page p on true
           left join characters ch on ch.id = p.notes_by
           order by p.updated_at desc, p.solar_system_id"#,
        map_id,
        term,
        query.kind.map(IntelKind::as_str),
        ids.as_deref(),
        query.limit.unwrap_or(50).clamp(1, 200),
        query.offset.unwrap_or(0).max(0),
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
    Ok(IntelPage {
        total,
        systems: rows
            .into_iter()
            .filter_map(|r| {
                Some(SystemIntel {
                    system: systems.remove(&r.id?)?,
                    map_solar_system_id: r.placement_id,
                    alias: r.alias,
                    status: r.status.unwrap_or_default(),
                    occupying_group: r.occupying_group,
                    callout: r.callout.zip(r.set_at).map(|(text, set_at)| Callout {
                        text,
                        set_at,
                        set_by: r.set_by,
                        expires_at: r.expires_at,
                    }),
                    notes: r.notes,
                    notes_edited: r.notes_at.map(|at| NotesStamp {
                        at,
                        by: r.notes_by,
                        character_id: r.notes_by_id,
                    }),
                    updated_at: r.updated_at?,
                })
            })
            .collect(),
    })
}
