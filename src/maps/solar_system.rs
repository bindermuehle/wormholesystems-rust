//! Placed solar systems: placing, moving, removing, and aliasing systems on a map. All
//! are Member+ (see [access.md](../../docs/database/access.md)).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use sqlx::PgPool;

use super::access::require_role;
use super::command::{CommandOutput, Effect, MapCommand, Tx, run};
use super::error::{MapError, Result};
use super::removal::Removal;
use super::store::placements::{self, NewPlacement};
use super::{Actor, Role};
use crate::realtime::MapEvent;

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct MapSolarSystem {
    pub id: i64,
    pub map_id: i64,
    /// `None` for a ghost: the far side of a wormhole nobody has been through yet.
    pub solar_system_id: Option<i64>,
    pub position_x: f64,
    pub position_y: f64,
    pub alias: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AddSystem {
    pub map_id: i64,
    pub solar_system_id: i64,
    pub x: f64,
    pub y: f64,
    pub alias: Option<String>,
}

/// Place a solar system on a map. The system must exist in the SDE and not already be on
/// the map. Adding a system does not touch its persisted details.
pub async fn add_system(pool: &PgPool, actor: Actor, cmd: AddSystem) -> Result<MapSolarSystem> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_add_system(tx: &mut Tx<'_>, cmd: AddSystem) -> Result<Effect> {
    let name = sqlx::query_scalar!(
        "select name from solar_systems where id = $1",
        cmd.solar_system_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| MapError::Validation(format!("unknown solar system {}", cmd.solar_system_id)))?;

    let already = sqlx::query_scalar!(
        "select exists(select 1 from map_solar_systems where map_id = $1 and solar_system_id = $2)",
        cmd.map_id,
        cmd.solar_system_id,
    )
    .fetch_one(&mut **tx)
    .await?
    .unwrap_or(false);
    if already {
        return Err(MapError::Conflict("system already on the map".into()));
    }

    let placed = placements::insert(
        tx,
        cmd.map_id,
        &NewPlacement::system(cmd.solar_system_id, cmd.x, cmd.y, cmd.alias.as_deref()),
    )
    .await?;

    let inverse = MapCommand::RemoveSystems(RemoveSystems {
        map_id: cmd.map_id,
        map_solar_system_ids: vec![placed.id],
    });
    let event = MapEvent::SystemAdded {
        map_id: cmd.map_id,
        map_solar_system_id: placed.id,
    };
    Ok(Effect::new(
        "systems.added",
        format!("added {name}"),
        CommandOutput::System(Box::new(placed)),
    )
    .undo_with(inverse)
    .emit(event))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct RemoveSystem {
    pub map_id: i64,
    pub map_solar_system_id: i64,
}

/// Remove a system from a map. Cascades the system's signatures and any connections it
/// is an endpoint of; its persisted details survive.
pub async fn remove_system(pool: &PgPool, actor: Actor, cmd: RemoveSystem) -> Result<()> {
    run(pool, actor, cmd).await
}

/// An effect that changed nothing. No inverse, so it stays out of the undo history: pressing
/// delete on a pinned system should not leave a step that undoes to nothing.
fn kept(kind: &'static str, label: &'static str) -> Effect {
    Effect::new(kind, label, CommandOutput::Count(0)).entries(0)
}

pub(super) async fn apply_remove_system(tx: &mut Tx<'_>, cmd: RemoveSystem) -> Result<Effect> {
    let protected = sqlx::query_scalar!(
        r#"select (is_home or is_pinned) as "protected!" from map_solar_systems
           where id = $1 and map_id = $2"#,
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    if protected {
        return Ok(kept("systems.removed", "kept a protected system"));
    }

    // Its edges, the scans at both ends of them and the ghosts left hanging go with it, in
    // one snapshot, so one undo brings all of it back.
    let removed = Removal::new(cmd.map_id)
        .systems(&[cmd.map_solar_system_id])
        .apply(tx)
        .await?;
    if removed.systems.is_empty() {
        return Err(MapError::NotFound);
    }
    let label = format!("removed {}", systems_label(removed.systems.len()));
    let events = removed.events();
    Ok(Effect::new("systems.removed", label, CommandOutput::None)
        .undo_with(removed.undo())
        .emit_all(events))
}

fn systems_label(n: usize) -> String {
    match n {
        1 => "a system".to_string(),
        n => format!("{n} systems"),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct RemoveSystems {
    pub map_id: i64,
    pub map_solar_system_ids: Vec<i64>,
}

/// Remove several placed systems at once (multi-select delete). Same cascade as
/// [`remove_system`]. Returns the number actually removed; an empty id list is a no-op.
pub async fn remove_systems(pool: &PgPool, actor: Actor, cmd: RemoveSystems) -> Result<u64> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_remove_systems(tx: &mut Tx<'_>, cmd: RemoveSystems) -> Result<Effect> {
    // Home and pinned systems are deliberate markers that every sweep passes over, so a
    // marquee across the chain must not take them either.
    let rows = sqlx::query!(
        r#"select id, (is_home or is_pinned) as "protected!"
           from map_solar_systems where map_id = $1 and id = any($2)"#,
        cmd.map_id,
        &cmd.map_solar_system_ids,
    )
    .fetch_all(&mut **tx)
    .await?;
    let removable: Vec<i64> = rows.iter().filter(|r| !r.protected).map(|r| r.id).collect();
    let held = rows.len() - removable.len();

    if removable.is_empty() {
        // A protected system is passed over rather than failing the whole delete.
        return Ok(kept("systems.removed", "kept the protected systems"));
    }

    // Same cascade as the single removal.
    let removed = Removal::new(cmd.map_id)
        .systems(&removable)
        .apply(tx)
        .await?;
    let deleted = removed.systems.len();

    let label = match held {
        0 => format!("removed {}", systems_label(deleted)),
        n => format!("removed {} (kept {n} protected)", systems_label(deleted)),
    };
    let events = removed.events();
    Ok(Effect::new(
        "systems.removed",
        label,
        CommandOutput::Count(u64::try_from(deleted).expect("a usize fits in u64")),
    )
    .entries(deleted)
    .undo_with(removed.undo())
    .emit_all(events))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct ClearMap {
    pub map_id: i64,
}

/// Remove every placed system on a map except the home system and any pinned systems.
/// Connections to removed systems cascade. Returns the number removed.
pub async fn clear_map(pool: &PgPool, actor: Actor, cmd: ClearMap) -> Result<u64> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_clear_map(tx: &mut Tx<'_>, cmd: ClearMap) -> Result<Effect> {
    let doomed: Vec<i64> = sqlx::query_scalar!(
        "select id from map_solar_systems
         where map_id = $1 and not is_home and not is_pinned",
        cmd.map_id,
    )
    .fetch_all(&mut **tx)
    .await?;
    // Exactly the rows selected. Matching the condition again would also take a placement
    // committed since the select, which the undo then could not bring back. The kept
    // systems lose the scans of the holes that led off the map with the rest.
    let removed = Removal::new(cmd.map_id).systems(&doomed).apply(tx).await?;
    let deleted = removed.systems.len();
    let signature_events: Vec<MapEvent> = removed
        .signature_systems
        .iter()
        .map(|&solar_system_id| MapEvent::SignatureChanged {
            map_id: cmd.map_id,
            solar_system_id,
        })
        .collect();
    Ok(Effect::new(
        "map.cleared",
        format!("cleared the map ({deleted} systems)"),
        CommandOutput::Count(u64::try_from(deleted).expect("a usize fits in u64")),
    )
    .entries(deleted)
    .undo_with(removed.undo())
    .emit(MapEvent::MapUpdated { map_id: cmd.map_id })
    .emit_all(signature_events))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct MoveSystem {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub x: f64,
    pub y: f64,
}

/// Move a placed system to a new position.
pub async fn move_system(pool: &PgPool, actor: Actor, cmd: MoveSystem) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_move_system(tx: &mut Tx<'_>, cmd: MoveSystem) -> Result<Effect> {
    let before = sqlx::query!(
        "select position_x, position_y, is_pinned from map_solar_systems
         where id = $1 and map_id = $2",
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    // The server holds the drag lock too, rather than trusting the client. Home is not
    // pinned by being home: it can be dragged around like anything else.
    if before.is_pinned {
        return Ok(kept("systems.moved", "a pinned system stayed put"));
    }
    placements::move_unpinned(tx, cmd.map_id, cmd.map_solar_system_id, cmd.x, cmd.y).await?;
    let inverse = MapCommand::MoveSystem(MoveSystem {
        map_id: cmd.map_id,
        map_solar_system_id: cmd.map_solar_system_id,
        x: before.position_x,
        y: before.position_y,
    });
    Ok(
        Effect::new("systems.moved", "moved a system", CommandOutput::None)
            .undo_with(inverse)
            .emit(MapEvent::SystemMoved {
                map_id: cmd.map_id,
                map_solar_system_id: cmd.map_solar_system_id,
            }),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SystemMove {
    pub map_solar_system_id: i64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct MoveSystems {
    pub map_id: i64,
    pub moves: Vec<SystemMove>,
}

/// Move several placed systems at once (multi-drag), in one transaction.
pub async fn move_systems(pool: &PgPool, actor: Actor, cmd: MoveSystems) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_move_systems(tx: &mut Tx<'_>, cmd: MoveSystems) -> Result<Effect> {
    let ids: Vec<i64> = cmd.moves.iter().map(|m| m.map_solar_system_id).collect();
    // Only the ones that will actually move, so undo puts back exactly what shifted. Locked
    // here in id order, not the client's, so two moves over the same rows take them in the
    // same order. The map lock already serializes them; this keeps it so without one.
    let before: Vec<SystemMove> = sqlx::query!(
        "select id, position_x, position_y from map_solar_systems
         where map_id = $1 and id = any($2) and not is_pinned
         order by id
         for update",
        cmd.map_id,
        &ids,
    )
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|r| SystemMove {
        map_solar_system_id: r.id,
        x: r.position_x,
        y: r.position_y,
    })
    .collect();

    if before.is_empty() {
        return Ok(kept("systems.moved", "the pinned systems stayed put"));
    }

    let movable: std::collections::HashSet<i64> =
        before.iter().map(|m| m.map_solar_system_id).collect();
    // A system named twice lands where the client put it last, as it did one row at a time.
    let moves: std::collections::BTreeMap<i64, (f64, f64)> = cmd
        .moves
        .iter()
        .filter(|m| movable.contains(&m.map_solar_system_id))
        .map(|m| (m.map_solar_system_id, (m.x, m.y)))
        .collect();
    placements::move_many_unpinned(tx, cmd.map_id, &moves).await?;
    let count = movable.len();
    let label = if count == 1 {
        "moved a system".to_string()
    } else {
        format!("moved {count} systems")
    };
    let inverse = MapCommand::MoveSystems(MoveSystems {
        map_id: cmd.map_id,
        moves: before,
    });
    Ok(Effect::new("systems.moved", label, CommandOutput::None)
        .entries(count)
        .undo_with(inverse)
        .emit(MapEvent::MapUpdated { map_id: cmd.map_id }))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetAlias {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub alias: Option<String>,
}

/// Set or clear a placement's ephemeral alias.
pub async fn set_alias(pool: &PgPool, actor: Actor, cmd: SetAlias) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_alias(tx: &mut Tx<'_>, cmd: SetAlias) -> Result<Effect> {
    let before = sqlx::query_scalar!(
        "select alias from map_solar_systems where id = $1 and map_id = $2",
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    sqlx::query!(
        "update map_solar_systems set alias = $1 where id = $2 and map_id = $3",
        cmd.alias.as_deref(),
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .execute(&mut **tx)
    .await?;
    let label = match &cmd.alias {
        Some(alias) => format!("renamed a system to {alias}"),
        None => "cleared a system alias".to_string(),
    };
    let inverse = MapCommand::SetAlias(SetAlias {
        map_id: cmd.map_id,
        map_solar_system_id: cmd.map_solar_system_id,
        alias: before,
    });
    Ok(Effect::new("systems.aliased", label, CommandOutput::None)
        .undo_with(inverse)
        .emit(MapEvent::SystemDetailsChanged {
            map_id: cmd.map_id,
            map_solar_system_id: cmd.map_solar_system_id,
        }))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetStatus {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub status: super::SystemStatus,
}

/// Set a placed system's intel status. Upserts the map's row for the system, keyed by the
/// placement's `(map_id, solar_system_id)`.
pub async fn set_status(pool: &PgPool, actor: Actor, cmd: SetStatus) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_status(tx: &mut Tx<'_>, cmd: SetStatus) -> Result<Effect> {
    let before = intel(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    let change = IntelChange {
        status: Some(cmd.status),
        ..IntelChange::default()
    };
    let elsewhere = write_intel(tx, cmd.map_id, cmd.map_solar_system_id, &change).await?;
    let label = format!("set a system to {}", cmd.status.as_str());
    let inverse = MapCommand::SetStatus(SetStatus {
        status: before.status,
        ..cmd
    });
    Ok(intel_changed(
        "systems.status",
        label,
        cmd.map_id,
        cmd.map_solar_system_id,
        inverse,
    )
    .emit_all(elsewhere))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetOccupier {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub occupier: Option<String>,
}

/// Set or clear who occupies a placed system (free text, like the alias). Upserts the
/// map's row for the system.
pub async fn set_occupier(pool: &PgPool, actor: Actor, cmd: SetOccupier) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_occupier(tx: &mut Tx<'_>, cmd: SetOccupier) -> Result<Effect> {
    let before = intel(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    let change = IntelChange {
        occupier: TextChange::Set(cmd.occupier.clone()),
        ..IntelChange::default()
    };
    let elsewhere = write_intel(tx, cmd.map_id, cmd.map_solar_system_id, &change).await?;
    let label = match &cmd.occupier {
        Some(occupier) => format!("set the occupier to {occupier}"),
        None => "cleared an occupier".to_string(),
    };
    let inverse = MapCommand::SetOccupier(SetOccupier {
        occupier: before.occupier,
        ..cmd
    });
    Ok(intel_changed(
        "systems.occupier",
        label,
        cmd.map_id,
        cmd.map_solar_system_id,
        inverse,
    )
    .emit_all(elsewhere))
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetNotes {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub notes: Option<String>,
    /// The notes as the editor last read them, `null` for none. When they no longer match
    /// what is stored, someone else saved in between and the write is refused (409) instead
    /// of overwriting theirs. Left out, the write goes through as it is: undo and redo put
    /// back a known state and never carry it.
    #[serde(
        default,
        deserialize_with = "super::double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub expected: Option<Option<String>>,
}

/// Notes as their row holds them: the text, who wrote it first and who changed it last.
/// Notes older than the columns have no author, and a character deleted since is gone
/// from them too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredNotes {
    pub text: String,
    pub created_at: Option<DateTime<Utc>>,
    pub created_by: Option<i64>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<i64>,
}

/// Put a system's notes back exactly as they were, authors and times included, or take
/// them away again. Internal, the inverse of [`SetNotes`] and of itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreNotes {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub notes: Option<StoredNotes>,
}

/// Set or clear a placed system's notes (markdown free text). Member+ only, like every
/// other intel write; upserts the map's row for the system. The first to write them stays
/// their author through later edits, until they are cleared.
pub async fn set_notes(pool: &PgPool, actor: Actor, cmd: SetNotes) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_notes(tx: &mut Tx<'_>, cmd: SetNotes) -> Result<Effect> {
    let before = notes_of(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    if let Some(expected) = &cmd.expected {
        still_expected(before.as_ref(), expected.as_deref())?;
    }
    let notes = stamped_notes(tx, before.as_ref(), cmd.notes.as_deref()).await?;
    let elsewhere = write_notes(tx, cmd.map_id, cmd.map_solar_system_id, notes.as_ref()).await?;
    Ok(notes_changed(
        "systems.notes",
        "edited notes",
        cmd.map_id,
        cmd.map_solar_system_id,
        before,
    )
    .emit_all(elsewhere))
}

/// Refuse a save made over other notes than the `expected` ones. The map's lock is held, so
/// nothing can land between the read of `before` and the write. Empty and absent are the
/// same note.
pub(super) fn still_expected(before: Option<&StoredNotes>, expected: Option<&str>) -> Result<()> {
    if expected.unwrap_or_default() == before.map_or("", |notes| notes.text.as_str()) {
        return Ok(());
    }
    Err(MapError::Conflict(
        "someone else edited these notes since you opened them".into(),
    ))
}

/// The notes to store for `text` written over `before`, stamped with who wrote them.
pub(super) async fn stamped_notes(
    tx: &mut Tx<'_>,
    before: Option<&StoredNotes>,
    text: Option<&str>,
) -> Result<Option<StoredNotes>> {
    Ok(match text.filter(|text| !text.is_empty()) {
        None => None,
        // Saved as they stood: nobody edited anything, so nobody is named for it.
        Some(text) if before.is_some_and(|b| b.text == text) => before.cloned(),
        Some(text) => {
            let stamp = sqlx::query!(r#"select now() as "now!", acting_character() as author"#)
                .fetch_one(&mut **tx)
                .await?;
            let (created_at, created_by) = match before {
                Some(before) => (before.created_at, before.created_by),
                None => (Some(stamp.now), stamp.author),
            };
            Some(StoredNotes {
                text: text.to_string(),
                created_at,
                created_by,
                updated_at: Some(stamp.now),
                updated_by: stamp.author,
            })
        }
    })
}

pub(super) async fn apply_restore_notes(tx: &mut Tx<'_>, cmd: RestoreNotes) -> Result<Effect> {
    let before = notes_of(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    let elsewhere =
        write_notes(tx, cmd.map_id, cmd.map_solar_system_id, cmd.notes.as_ref()).await?;
    Ok(notes_changed(
        "systems.notes_restored",
        "put notes back",
        cmd.map_id,
        cmd.map_solar_system_id,
        before,
    )
    .emit_all(elsewhere))
}

/// The notes on a placement's system, if any are written. Refuses a ghost as the rest of
/// the intel does.
async fn notes_of(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
) -> Result<Option<StoredNotes>> {
    let row = sqlx::query!(
        r#"select mss.solar_system_id, d.notes as "notes?",
                  d.notes_created_at as "created_at?", d.notes_created_by as "created_by?",
                  d.notes_updated_at as "updated_at?", d.notes_updated_by as "updated_by?"
           from map_solar_systems mss
           left join map_systems d
               on d.map_id = map_root($2) and d.solar_system_id = mss.solar_system_id
           where mss.id = $1 and mss.map_id = $2"#,
        map_solar_system_id,
        map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    if row.solar_system_id.is_none() {
        return Err(MapError::Validation(
            "assign a system to that hole before recording intel on it".into(),
        ));
    }
    Ok(row
        .notes
        .filter(|text| !text.is_empty())
        .map(|text| StoredNotes {
            text,
            created_at: row.created_at,
            created_by: row.created_by,
            updated_at: row.updated_at,
            updated_by: row.updated_by,
        }))
}

/// Write the notes of the system behind a placement, or clear them with `None`. The row
/// is the map's, as in [`write_intel`], and the other tabs' events come back the same way.
async fn write_notes(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
    notes: Option<&StoredNotes>,
) -> Result<Vec<MapEvent>> {
    sqlx::query!(
        "insert into map_systems
             (map_id, solar_system_id, notes, notes_created_at, notes_created_by,
              notes_updated_at, notes_updated_by)
         -- A character deleted since the notes were written cannot be named by ones put back.
         select map_root($1), solar_system_id, $3, $4,
                (select id from characters where id = $5), $6,
                (select id from characters where id = $7)
         from map_solar_systems where id = $2 and map_id = $1
         on conflict (map_id, solar_system_id) do update set
             notes = excluded.notes,
             notes_created_at = excluded.notes_created_at,
             notes_created_by = excluded.notes_created_by,
             notes_updated_at = excluded.notes_updated_at,
             notes_updated_by = excluded.notes_updated_by,
             updated_at = now()",
        map_id,
        map_solar_system_id,
        notes.map(|n| n.text.as_str()),
        notes.and_then(|n| n.created_at),
        notes.and_then(|n| n.created_by),
        notes.and_then(|n| n.updated_at),
        notes.and_then(|n| n.updated_by),
    )
    .execute(&mut **tx)
    .await?;
    super::tabs::drawn_elsewhere(tx, map_id, map_solar_system_id).await
}

/// The effect of a notes write: undone by putting back what was written before.
fn notes_changed(
    kind: &'static str,
    label: &'static str,
    map_id: i64,
    map_solar_system_id: i64,
    before: Option<StoredNotes>,
) -> Effect {
    intel_changed(
        kind,
        label,
        map_id,
        map_solar_system_id,
        MapCommand::RestoreNotes(RestoreNotes {
            map_id,
            map_solar_system_id,
            notes: before,
        }),
    )
}

/// The longest a callout may be: it is read off a node at a glance.
pub const MAX_CALLOUT_CHARS: usize = 100;

/// The longest a callout may be asked to stand before it lapses: a week.
const MAX_CALLOUT_MINUTES: i32 = 7 * 24 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetCallout {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    /// The line to show on the node, at most 100 characters. `null` or blank clears it.
    pub callout: Option<String>,
    /// Minutes until it lapses on its own, a week at most. `null` or left out, it stands
    /// until somebody clears it.
    #[serde(default)]
    pub expires_in_minutes: Option<i32>,
}

/// A callout as its row holds it, so that putting one back says who set it and when, and
/// not that whoever pressed undo just did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredCallout {
    pub text: String,
    pub set_at: DateTime<Utc>,
    pub set_by: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// Put a system's callout back exactly as it was, or take it away again. Internal, the
/// inverse of [`SetCallout`] and of itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreCallout {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub callout: Option<StoredCallout>,
}

/// Set or clear the callout on a placed system: one short line shown on the node, for what
/// is true right now. Member+ only, like every other intel write. It is the acting
/// character's, as of now, and replaces whatever stood there.
pub async fn set_callout(pool: &PgPool, actor: Actor, cmd: SetCallout) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_callout(tx: &mut Tx<'_>, cmd: SetCallout) -> Result<Effect> {
    let before = callout_of(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    let callout = stamped_callout(tx, cmd.callout.as_deref(), cmd.expires_in_minutes).await?;
    let elsewhere =
        write_callout(tx, cmd.map_id, cmd.map_solar_system_id, callout.as_ref()).await?;
    // Two kinds, so the journal says which without anyone reading the label: the activity
    // alerts post a callout going up and one coming down as different things.
    let (kind, label) = match &callout {
        Some(callout) => ("systems.callout", format!("called out: {}", callout.text)),
        None => ("systems.callout_cleared", "cleared a callout".to_string()),
    };
    Ok(
        callout_changed(kind, label, cmd.map_id, cmd.map_solar_system_id, before)
            .emit_all(elsewhere),
    )
}

/// The callout to store for `text`, stamped with who set it and when it lapses, or `None`
/// to clear it. Refuses one that is too long or stands too long.
pub(super) async fn stamped_callout(
    tx: &mut Tx<'_>,
    text: Option<&str>,
    expires_in_minutes: Option<i32>,
) -> Result<Option<StoredCallout>> {
    let text = text.map(str::trim).filter(|text| !text.is_empty());
    if text.is_some_and(|text| text.chars().count() > MAX_CALLOUT_CHARS) {
        return Err(MapError::Validation(format!(
            "a callout is at most {MAX_CALLOUT_CHARS} characters"
        )));
    }
    if expires_in_minutes.is_some_and(|minutes| !(1..=MAX_CALLOUT_MINUTES).contains(&minutes)) {
        return Err(MapError::Validation(
            "a callout lapses after a minute at the least and a week at the most".into(),
        ));
    }
    Ok(match text {
        Some(text) => {
            let stamp = sqlx::query!(r#"select now() as "now!", acting_character() as set_by"#)
                .fetch_one(&mut **tx)
                .await?;
            Some(StoredCallout {
                text: text.to_string(),
                set_at: stamp.now,
                set_by: stamp.set_by,
                expires_at: expires_in_minutes
                    .map(|minutes| stamp.now + chrono::Duration::minutes(i64::from(minutes))),
            })
        }
        None => None,
    })
}

pub(super) async fn apply_restore_callout(tx: &mut Tx<'_>, cmd: RestoreCallout) -> Result<Effect> {
    let before = callout_of(tx, cmd.map_id, cmd.map_solar_system_id).await?;
    let elsewhere = write_callout(
        tx,
        cmd.map_id,
        cmd.map_solar_system_id,
        cmd.callout.as_ref(),
    )
    .await?;
    let label = match &cmd.callout {
        Some(callout) => format!("put back a callout: {}", callout.text),
        None => "took a callout back".to_string(),
    };
    Ok(callout_changed(
        "systems.callout_restored",
        label,
        cmd.map_id,
        cmd.map_solar_system_id,
        before,
    )
    .emit_all(elsewhere))
}

/// The callout standing on a placement's system, if one is. One that has lapsed is none:
/// nobody sees it any more, so there is nothing an undo should bring back. Refuses a
/// ghost as the rest of the intel does.
async fn callout_of(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
) -> Result<Option<StoredCallout>> {
    let row = sqlx::query!(
        r#"select mss.solar_system_id, co.text as "text?", co.set_at as "set_at?",
                  co.set_by_id as "set_by?", co.expires_at as "expires_at?"
           from map_solar_systems mss
           left join map_system_callouts co
               on co.map_id = map_root($2) and co.solar_system_id = mss.solar_system_id
           where mss.id = $1 and mss.map_id = $2"#,
        map_solar_system_id,
        map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    if row.solar_system_id.is_none() {
        return Err(MapError::Validation(
            "assign a system to that hole before recording intel on it".into(),
        ));
    }
    Ok(row
        .text
        .zip(row.set_at)
        .map(|(text, set_at)| StoredCallout {
            text,
            set_at,
            set_by: row.set_by,
            expires_at: row.expires_at,
        }))
}

/// Write the callout of the system behind a placement, or clear it with `None`. The row
/// is the map's, as in [`write_intel`], and the other tabs' events come back the same way.
async fn write_callout(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
    callout: Option<&StoredCallout>,
) -> Result<Vec<MapEvent>> {
    sqlx::query!(
        "insert into map_systems
             (map_id, solar_system_id, callout, callout_at, callout_by, callout_expires_at)
         -- A character deleted since the callout was set cannot be named by one put back.
         select map_root($1), solar_system_id, $3, $4,
                (select id from characters where id = $5), $6
         from map_solar_systems where id = $2 and map_id = $1
         on conflict (map_id, solar_system_id) do update set
             callout = excluded.callout,
             callout_at = excluded.callout_at,
             callout_by = excluded.callout_by,
             callout_expires_at = excluded.callout_expires_at,
             updated_at = now()",
        map_id,
        map_solar_system_id,
        callout.map(|c| c.text.as_str()),
        callout.map(|c| c.set_at),
        callout.and_then(|c| c.set_by),
        callout.and_then(|c| c.expires_at),
    )
    .execute(&mut **tx)
    .await?;
    super::tabs::drawn_elsewhere(tx, map_id, map_solar_system_id).await
}

/// The effect of a callout write: undone by putting back what stood there before.
fn callout_changed(
    kind: &'static str,
    label: String,
    map_id: i64,
    map_solar_system_id: i64,
    before: Option<StoredCallout>,
) -> Effect {
    intel_changed(
        kind,
        label,
        map_id,
        map_solar_system_id,
        MapCommand::RestoreCallout(RestoreCallout {
            map_id,
            map_solar_system_id,
            callout: before,
        }),
    )
}

/// The intel recorded against a placement's system, as it stands.
struct Intel {
    status: super::SystemStatus,
    occupier: Option<String>,
}

/// Which intel columns a write sets. `None` leaves the status as it is.
#[derive(Default)]
struct IntelChange {
    status: Option<super::SystemStatus>,
    occupier: TextChange,
}

/// A text column a write leaves alone or sets, where setting `None` clears it.
#[derive(Default)]
enum TextChange {
    #[default]
    Keep,
    Set(Option<String>),
}

impl TextChange {
    fn is_set(&self) -> bool {
        matches!(self, TextChange::Set(_))
    }

    fn value(&self) -> Option<&str> {
        match self {
            TextChange::Set(value) => value.as_deref(),
            TextChange::Keep => None,
        }
    }
}

/// A placement's intel, or a plain refusal when it is still a ghost. Intel is keyed by
/// system rather than by placement, so a ghost has nowhere to put it yet.
async fn intel(tx: &mut Tx<'_>, map_id: i64, map_solar_system_id: i64) -> Result<Intel> {
    let row = sqlx::query!(
        r#"select mss.solar_system_id,
                  coalesce(d.status, 'unknown') as "status!: super::SystemStatus",
                  d.occupying_group
           from map_solar_systems mss
           left join map_systems d
               on d.map_id = map_root($2) and d.solar_system_id = mss.solar_system_id
           where mss.id = $1 and mss.map_id = $2"#,
        map_solar_system_id,
        map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    if row.solar_system_id.is_none() {
        return Err(MapError::Validation(
            "assign a system to that hole before recording intel on it".into(),
        ));
    }
    Ok(Intel {
        status: row.status,
        occupier: row.occupying_group,
    })
}

/// Upsert the system's row behind a placement, setting only the columns the change names.
/// A row made here starts from the column defaults for the rest.
///
/// Intel is the map's, not the tab's: the row is the one every tab reads, and the events
/// for the placements the other tabs draw of that system are handed back.
async fn write_intel(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
    change: &IntelChange,
) -> Result<Vec<MapEvent>> {
    #[expect(
        clippy::as_conversions,
        reason = "sqlx's `as` type override for a typed parameter, not a value conversion"
    )]
    sqlx::query!(
        "insert into map_systems
             (map_id, solar_system_id, status, occupying_group)
         select map_root($1), solar_system_id, coalesce($3, 'unknown'::system_status), $5
         from map_solar_systems where id = $2 and map_id = $1
         on conflict (map_id, solar_system_id) do update set
             status = coalesce($3, map_systems.status),
             occupying_group = case when $4 then excluded.occupying_group
                                    else map_systems.occupying_group end,
             updated_at = now()",
        map_id,
        map_solar_system_id,
        change.status as Option<super::SystemStatus>,
        change.occupier.is_set(),
        change.occupier.value(),
    )
    .execute(&mut **tx)
    .await?;
    super::tabs::drawn_elsewhere(tx, map_id, map_solar_system_id).await
}

/// The effect of an intel write: one placement's details changed, and `inverse` puts back
/// what they were.
fn intel_changed(
    kind: &'static str,
    label: impl Into<String>,
    map_id: i64,
    map_solar_system_id: i64,
    inverse: MapCommand,
) -> Effect {
    Effect::new(kind, label, CommandOutput::None)
        .undo_with(inverse)
        .emit(MapEvent::SystemDetailsChanged {
            map_id,
            map_solar_system_id,
        })
}

/// Who wrote something and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct NotesStamp {
    pub at: DateTime<Utc>,
    /// The character. `None` when that character is gone.
    pub by: Option<String>,
    /// That character's id, for a portrait. Gone with the name.
    pub character_id: Option<i64>,
}

/// A placed system's member-gated intel details: the notes and who wrote them. Viewers
/// never receive this: the read itself requires Member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SystemDetails {
    pub notes: Option<String>,
    /// Who first wrote the notes. `None` without notes, and for notes older than the
    /// record of it.
    pub notes_created: Option<NotesStamp>,
    /// The last change to the notes since they were first written, if there was one.
    pub notes_edited: Option<NotesStamp>,
}

/// The member-gated details for a placement. `Forbidden` for viewers.
pub async fn system_details(
    pool: &PgPool,
    actor: Actor,
    map_id: i64,
    map_solar_system_id: i64,
) -> Result<SystemDetails> {
    require_role(pool, map_id, actor.user_id, Role::Member).await?;
    let row = sqlx::query!(
        r#"select d.notes as "notes?",
                  d.notes_created_at as "created_at?", cb.name as "created_by?",
                  cb.id as "created_by_id?", ub.id as "edited_by_id?",
                  -- Still as first written: there is no edit to speak of.
                  case when d.notes_updated_at is distinct from d.notes_created_at
                       then d.notes_updated_at end as "edited_at?",
                  ub.name as "edited_by?"
           from map_solar_systems mss
           left join map_systems d
               on d.map_id = map_root($1) and d.solar_system_id = mss.solar_system_id
           left join characters cb on cb.id = d.notes_created_by
           left join characters ub on ub.id = d.notes_updated_by
           where mss.id = $2 and mss.map_id = $1"#,
        map_id,
        map_solar_system_id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(MapError::NotFound)?;
    Ok(SystemDetails {
        notes: row.notes,
        notes_created: row.created_at.map(|at| NotesStamp {
            at,
            by: row.created_by,
            character_id: row.created_by_id,
        }),
        notes_edited: row.edited_at.map(|at| NotesStamp {
            at,
            by: row.edited_by,
            character_id: row.edited_by_id,
        }),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetHome {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub value: bool,
}

/// Mark a placement as one of the map's home systems, or clear just that one. A map with two
/// chains that do not touch has a home for each, so there is no cap and nothing is replaced.
pub async fn set_home(pool: &PgPool, actor: Actor, cmd: SetHome) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_home(tx: &mut Tx<'_>, cmd: SetHome) -> Result<Effect> {
    let was = sqlx::query_scalar!(
        "select is_home from map_solar_systems where id = $1 and map_id = $2",
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    sqlx::query!(
        "update map_solar_systems set is_home = $1 where id = $2 and map_id = $3",
        cmd.value,
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .execute(&mut **tx)
    .await?;
    let inverse = MapCommand::SetHome(SetHome {
        value: was,
        ..cmd.clone()
    });
    let label = if cmd.value {
        "set a home system"
    } else {
        "cleared a home system"
    };
    Ok(Effect::new("systems.home", label, CommandOutput::None)
        .undo_with(inverse)
        .emit(MapEvent::SystemDetailsChanged {
            map_id: cmd.map_id,
            map_solar_system_id: cmd.map_solar_system_id,
        }))
}

/// How many rally points a map holds at once. Setting one more replaces the oldest.
pub const MAX_RALLY_POINTS: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetRally {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub value: bool,
}

/// Mark a placement as one of the map's rally points, or clear just that one. A map holds
/// up to [`MAX_RALLY_POINTS`]: setting one more clears the oldest, and setting one that
/// already is a rally point makes it the newest.
pub async fn set_rally(pool: &PgPool, actor: Actor, cmd: SetRally) -> Result<()> {
    run(pool, actor, cmd).await
}

/// When a placement became a rally point, `None` when it is not one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RallyMark {
    pub map_solar_system_id: i64,
    pub rallied_at: Option<DateTime<Utc>>,
}

/// Put rally points back exactly as they were. Internal, the inverse of [`SetRally`]: a set
/// can push the oldest rally point out as well as touch its own, and each has to return to
/// its old place in the order so the next eviction picks the one it would have.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreRallies {
    pub map_id: i64,
    pub marks: Vec<RallyMark>,
}

pub(super) async fn apply_set_rally(tx: &mut Tx<'_>, cmd: SetRally) -> Result<Effect> {
    // Two members setting rally points at once would each see room for theirs and leave
    // the map over the cap; the map lock every command runs under has them take turns.
    let rallied_at = sqlx::query_scalar!(
        "select rallied_at from map_solar_systems where id = $1 and map_id = $2",
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(MapError::NotFound)?;
    let mut before = vec![RallyMark {
        map_solar_system_id: cmd.map_solar_system_id,
        rallied_at,
    }];

    if cmd.value {
        let others = sqlx::query!(
            r#"select id, rallied_at as "rallied_at!" from map_solar_systems
               where map_id = $1 and rallied_at is not null and id <> $2
               order by rallied_at, id"#,
            cmd.map_id,
            cmd.map_solar_system_id,
        )
        .fetch_all(&mut **tx)
        .await?;
        // Room for this one, and the oldest of the rest make way.
        let excess = (others.len() + 1).saturating_sub(MAX_RALLY_POINTS);
        let evicted: Vec<RallyMark> = others
            .into_iter()
            .take(excess)
            .map(|o| RallyMark {
                map_solar_system_id: o.id,
                rallied_at: Some(o.rallied_at),
            })
            .collect();
        if !evicted.is_empty() {
            let ids: Vec<i64> = evicted.iter().map(|m| m.map_solar_system_id).collect();
            sqlx::query!(
                "update map_solar_systems set rallied_at = null
                 where map_id = $1 and id = any($2)",
                cmd.map_id,
                &ids,
            )
            .execute(&mut **tx)
            .await?;
        }
        before.extend(evicted);
    }

    sqlx::query!(
        "update map_solar_systems set rallied_at = case when $1 then now() end
         where id = $2 and map_id = $3",
        cmd.value,
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .execute(&mut **tx)
    .await?;

    let label = if cmd.value {
        "set a rally point"
    } else {
        "cleared a rally point"
    };
    let events = rally_events(cmd.map_id, &before);
    Ok(Effect::new("systems.rally", label, CommandOutput::None)
        .undo_with(MapCommand::RestoreRallies(RestoreRallies {
            map_id: cmd.map_id,
            marks: before,
        }))
        .emit_all(events))
}

pub(super) async fn apply_restore_rallies(tx: &mut Tx<'_>, cmd: RestoreRallies) -> Result<Effect> {
    let mut before = Vec::with_capacity(cmd.marks.len());
    for mark in cmd.marks {
        let current = sqlx::query_scalar!(
            "select rallied_at from map_solar_systems where id = $1 and map_id = $2",
            mark.map_solar_system_id,
            cmd.map_id,
        )
        .fetch_optional(&mut **tx)
        .await?;
        // A placement that has left the map since has nothing to put back.
        let Some(current) = current else { continue };
        sqlx::query!(
            "update map_solar_systems set rallied_at = $1 where id = $2 and map_id = $3",
            mark.rallied_at,
            mark.map_solar_system_id,
            cmd.map_id,
        )
        .execute(&mut **tx)
        .await?;
        before.push(RallyMark {
            map_solar_system_id: mark.map_solar_system_id,
            rallied_at: current,
        });
    }
    let events = rally_events(cmd.map_id, &before);
    Ok(Effect::new(
        "systems.rally",
        "changed the rally points",
        CommandOutput::None,
    )
    .undo_with(MapCommand::RestoreRallies(RestoreRallies {
        map_id: cmd.map_id,
        marks: before,
    }))
    .emit_all(events))
}

fn rally_events(map_id: i64, marks: &[RallyMark]) -> Vec<MapEvent> {
    marks
        .iter()
        .map(|m| MapEvent::SystemDetailsChanged {
            map_id,
            map_solar_system_id: m.map_solar_system_id,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetPinned {
    pub map_id: i64,
    pub map_solar_system_id: i64,
    pub value: bool,
}

/// Pin or unpin a placement. Pinned systems are drag-locked client-side and survive
/// "clear map". Any number of systems may be pinned.
pub async fn set_pinned(pool: &PgPool, actor: Actor, cmd: SetPinned) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_pinned(tx: &mut Tx<'_>, cmd: SetPinned) -> Result<Effect> {
    // Pinning holds the node still, roots the tree layout, and shields it from every sweep,
    // none of which mean anything for a hole nobody has been through.
    if cmd.value {
        let system = sqlx::query_scalar!(
            "select solar_system_id from map_solar_systems where id = $1 and map_id = $2",
            cmd.map_solar_system_id,
            cmd.map_id,
        )
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(MapError::NotFound)?;
        if system.is_none() {
            return Err(MapError::Validation(
                "assign a system to that hole before pinning it".into(),
            ));
        }
    }
    let updated = sqlx::query!(
        "update map_solar_systems set is_pinned = $1 where id = $2 and map_id = $3",
        cmd.value,
        cmd.map_solar_system_id,
        cmd.map_id,
    )
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(MapError::NotFound);
    }
    let inverse = MapCommand::SetPinned(SetPinned {
        map_id: cmd.map_id,
        map_solar_system_id: cmd.map_solar_system_id,
        value: !cmd.value,
    });
    let label = if cmd.value {
        "pinned a system"
    } else {
        "unpinned a system"
    };
    Ok(Effect::new("systems.pinned", label, CommandOutput::None)
        .undo_with(inverse)
        .emit(MapEvent::SystemDetailsChanged {
            map_id: cmd.map_id,
            map_solar_system_id: cmd.map_solar_system_id,
        }))
}
