//! Structures a map has written down, ours or not, and how sure we are they still stand.
//!
//! A member writes one down by hand, or shares one they have items in (see
//! [`crate::asset_watch`]). Both end up as the same row: ESI only names a structure to
//! pilots on its access list, so one that was seeded behind enemy lines often needs its
//! name and system typed in all the same. The public ones need neither: EVE lists and names
//! those for everybody ([`crate::structures`]), and one of them is written down with a click.
//!
//! Writing is a map command like any other, with an undo. Sharing items is not: whether a
//! pilot's items speak for a structure is theirs to say and to take back, so it lives in a
//! table of its own that no undo touches.
//!
//! A pilot can also share all of theirs at once (`map_user_settings.asset_structures_shared`).
//! Nothing is written down for those: they are on the map's list for as long as the pilot
//! shares them, until a member writes something about one ([`write_shared`]).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::command::{CommandOutput, Effect, MapCommand, Tx, run};
use super::error::{MapError, Result};
use super::view::{SystemSearchResult, systems_for};
use super::{Actor, text_enum};
use crate::esi::entities::Structure;
use crate::organizations::{Organization, OrganizationKind, OrganizationRef};
use crate::realtime::MapEvent;

const MAX_LINE: usize = 100;
const MAX_NOTES: usize = 10_000;

/// What a member writes about a structure. Blank text counts as nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct StructureFields {
    pub solar_system_id: Option<i64>,
    pub type_id: Option<i64>,
    pub name: Option<String>,
    /// Who owns it. One that was never looked up is not known here, see
    /// [`crate::organizations::lookup`].
    pub owner: Option<OrganizationRef>,
    /// Markdown.
    pub notes: Option<String>,
    /// It is known to be gone.
    pub gone: bool,
}

impl StructureFields {
    /// The owner's id, if it is of this kind.
    fn owner_id(&self, kind: OrganizationKind) -> Option<i64> {
        self.owner.filter(|o| o.kind == kind).map(|o| o.id)
    }

    fn cleaned(self) -> Result<Self> {
        let line = |value: Option<String>, what: &str| -> Result<Option<String>> {
            let value = value
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());
            if value.as_ref().is_some_and(|v| v.chars().count() > MAX_LINE) {
                return Err(MapError::Validation(format!(
                    "{what} is at most {MAX_LINE} characters"
                )));
            }
            Ok(value)
        };
        let notes = self.notes.filter(|n| !n.trim().is_empty());
        if notes
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTES)
        {
            return Err(MapError::Validation(format!(
                "the notes are at most {MAX_NOTES} characters"
            )));
        }
        Ok(Self {
            name: line(self.name, "the name")?,
            notes,
            ..self
        })
    }
}

/// Write a structure down.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddMapStructure {
    pub map_id: i64,
    pub structure_id: Option<i64>,
    pub fields: StructureFields,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct UpdateMapStructure {
    pub map_id: i64,
    pub id: i64,
    pub fields: StructureFields,
    /// EVE's id for one written down without it. An id once set stays.
    #[serde(default)]
    #[ts(optional)]
    pub structure_id: Option<i64>,
    /// The `updated_at` the editor last read. When it is no longer that, someone else
    /// saved in between and this is a 409.
    #[serde(default)]
    #[ts(optional)]
    pub expected: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct RemoveMapStructure {
    pub map_id: i64,
    pub id: i64,
}

/// Put a structure back exactly as it was, whether it was changed or removed. Internal,
/// the inverse of the other three and of itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreMapStructure {
    pub map_id: i64,
    pub structure: StoredStructure,
}

/// A `map_structures` row, authors and times included.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredStructure {
    pub id: i64,
    pub structure_id: Option<i64>,
    pub solar_system_id: Option<i64>,
    pub type_id: Option<i64>,
    pub name: Option<String>,
    #[serde(default)]
    pub owner_corporation_id: Option<i64>,
    #[serde(default)]
    pub owner_alliance_id: Option<i64>,
    pub notes: Option<String>,
    pub gone_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<i64>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<i64>,
}

/// Ids from here on are things players put into space. Stations are far below.
const FIRST_SPAWNED: i64 = 1_000_000_000_000;

fn check_id(structure_id: Option<i64>) -> Result<()> {
    if structure_id.is_some_and(|id| id < FIRST_SPAWNED) {
        return Err(MapError::Validation(
            "that is not a player structure".into(),
        ));
    }
    Ok(())
}

async fn read_row(tx: &mut Tx<'_>, map_id: i64, id: i64) -> Result<Option<StoredStructure>> {
    Ok(sqlx::query_as!(
        StoredStructure,
        "select id, structure_id, solar_system_id, type_id, name, owner_corporation_id,
                owner_alliance_id, notes, gone_at, created_at, created_by, updated_at, updated_by
         from map_structures where map_id = map_root($1) and id = $2",
        map_id,
        id,
    )
    .fetch_optional(&mut **tx)
    .await?)
}

/// What to call a structure in the history: its name as written or as ESI has it, else
/// what it is.
async fn label(tx: &mut Tx<'_>, id: i64) -> Result<String> {
    Ok(sqlx::query_scalar!(
        r#"select coalesce(m.name, s.name, p.name, t.name, 'a structure') as "label!"
           from map_structures m
           left join map_structure_facts s on s.map_id = m.map_id
                and s.structure_id = m.structure_id
           left join public_structures p on p.id = m.structure_id
           left join types t on t.id = coalesce(m.type_id, s.type_id, p.type_id)
           where m.id = $1"#,
        id,
    )
    .fetch_one(&mut **tx)
    .await?)
}

/// A system or type that does not exist is the caller's mistake, not a broken constraint.
async fn check_references(tx: &mut Tx<'_>, fields: &StructureFields) -> Result<()> {
    let known = sqlx::query!(
        r#"select $1::bigint is null or exists(select 1 from solar_systems where id = $1)
                      as "system!",
                  $2::bigint is null or exists(select 1 from types where id = $2) as "kind!",
                  ($3::bigint is null or exists(select 1 from corporations where id = $3))
                  and ($4::bigint is null or exists(select 1 from alliances where id = $4))
                      as "owner!""#,
        fields.solar_system_id,
        fields.type_id,
        fields.owner_id(OrganizationKind::Corporation),
        fields.owner_id(OrganizationKind::Alliance),
    )
    .fetch_one(&mut **tx)
    .await?;
    if !known.system {
        return Err(MapError::Validation("unknown solar system".into()));
    }
    if !known.kind {
        return Err(MapError::Validation("unknown structure type".into()));
    }
    if !known.owner {
        return Err(MapError::Validation(
            "unknown corporation or alliance".into(),
        ));
    }
    Ok(())
}

/// The list is the whole map's, so every tab hears of it.
async fn announced(tx: &mut Tx<'_>, map_id: i64, effect: Effect) -> Result<Effect> {
    let tabs = super::tabs::family_ids(&mut **tx, map_id).await?;
    Ok(effect.emit_all(
        tabs.into_iter()
            .map(|map_id| MapEvent::HistoryChanged { map_id }),
    ))
}

pub(super) async fn apply_add_structure(tx: &mut Tx<'_>, cmd: AddMapStructure) -> Result<Effect> {
    check_id(cmd.structure_id)?;
    let fields = cmd.fields.cleaned()?;
    if cmd.structure_id.is_none() && fields.solar_system_id.is_none() {
        return Err(MapError::Validation("pick the system it is in".into()));
    }
    check_references(tx, &fields).await?;
    let id = sqlx::query_scalar!(
        "insert into map_structures
             (map_id, structure_id, solar_system_id, type_id, name, owner_corporation_id,
              owner_alliance_id, notes, gone_at, created_by, updated_by)
         values (map_root($1), $2, $3, $4, $5, $6, $7, $8, case when $9 then now() end,
                 acting_character(), acting_character())
         on conflict (map_id, structure_id) do nothing
         returning id",
        cmd.map_id,
        cmd.structure_id,
        fields.solar_system_id,
        fields.type_id,
        fields.name,
        fields.owner_id(OrganizationKind::Corporation),
        fields.owner_id(OrganizationKind::Alliance),
        fields.notes,
        fields.gone,
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| MapError::Conflict("the map already has this structure".into()))?;
    let label = label(tx, id).await?;
    let effect = Effect::new(
        "structures.added",
        format!("wrote down {label}"),
        CommandOutput::Count(u64::try_from(id).unwrap_or_default()),
    )
    .undo_with(MapCommand::RemoveMapStructure(RemoveMapStructure {
        map_id: cmd.map_id,
        id,
    }));
    announced(tx, cmd.map_id, effect).await
}

pub(super) async fn apply_update_structure(
    tx: &mut Tx<'_>,
    cmd: UpdateMapStructure,
) -> Result<Effect> {
    let before = read_row(tx, cmd.map_id, cmd.id)
        .await?
        .ok_or(MapError::NotFound)?;
    if cmd.expected.is_some_and(|at| at != before.updated_at) {
        return Err(MapError::Conflict(
            "someone else edited this structure since you opened it".into(),
        ));
    }
    check_id(cmd.structure_id)?;
    if cmd.structure_id.is_some()
        && before.structure_id.is_some()
        && cmd.structure_id != before.structure_id
    {
        return Err(MapError::Validation(
            "that link is to another structure".into(),
        ));
    }
    let structure_id = before.structure_id.or(cmd.structure_id);
    let fields = cmd.fields.cleaned()?;
    if structure_id.is_none() && fields.solar_system_id.is_none() {
        return Err(MapError::Validation("pick the system it is in".into()));
    }
    check_references(tx, &fields).await?;
    let updated = sqlx::query!(
        "update map_structures
         set structure_id = $8, solar_system_id = $2, type_id = $3, name = $4,
             owner_corporation_id = $5, owner_alliance_id = $6, notes = $7,
             gone_at = case when $9 then coalesce(gone_at, now()) end,
             updated_at = now(), updated_by = acting_character()
         where id = $1",
        cmd.id,
        fields.solar_system_id,
        fields.type_id,
        fields.name,
        fields.owner_id(OrganizationKind::Corporation),
        fields.owner_id(OrganizationKind::Alliance),
        fields.notes,
        structure_id,
        fields.gone,
    )
    .execute(&mut **tx)
    .await;
    match updated {
        Ok(_) => {}
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => {
            return Err(MapError::Validation(
                "the map already has this structure".into(),
            ));
        }
        Err(err) => return Err(err.into()),
    }
    let label = label(tx, cmd.id).await?;
    let effect = Effect::new(
        "structures.updated",
        format!("edited {label}"),
        CommandOutput::None,
    )
    .undo_with(MapCommand::RestoreMapStructure(RestoreMapStructure {
        map_id: cmd.map_id,
        structure: before,
    }));
    announced(tx, cmd.map_id, effect).await
}

pub(super) async fn apply_remove_structure(
    tx: &mut Tx<'_>,
    cmd: RemoveMapStructure,
) -> Result<Effect> {
    let before = read_row(tx, cmd.map_id, cmd.id)
        .await?
        .ok_or(MapError::NotFound)?;
    let label = label(tx, cmd.id).await?;
    sqlx::query!("delete from map_structures where id = $1", cmd.id)
        .execute(&mut **tx)
        .await?;
    let effect = Effect::new(
        "structures.removed",
        format!("removed {label}"),
        CommandOutput::None,
    )
    .undo_with(MapCommand::RestoreMapStructure(RestoreMapStructure {
        map_id: cmd.map_id,
        structure: before,
    }));
    announced(tx, cmd.map_id, effect).await
}

pub(super) async fn apply_restore_structure(
    tx: &mut Tx<'_>,
    cmd: RestoreMapStructure,
) -> Result<Effect> {
    let RestoreMapStructure { map_id, structure } = cmd;
    let before = read_row(tx, map_id, structure.id).await?;
    let restored = sqlx::query!(
        "insert into map_structures
             (id, map_id, structure_id, solar_system_id, type_id, name, owner_corporation_id,
              owner_alliance_id, notes, gone_at, created_at, created_by, updated_at, updated_by)
         overriding system value
         -- A character deleted since cannot be named by what is put back.
         values ($1, map_root($2), $3, $4, $5, $6, $7, $8, $9, $10,
                 $11, (select id from characters where id = $12),
                 $13, (select id from characters where id = $14))
         on conflict (id) do update set
             structure_id = excluded.structure_id,
             solar_system_id = excluded.solar_system_id, type_id = excluded.type_id,
             name = excluded.name, owner_corporation_id = excluded.owner_corporation_id,
             owner_alliance_id = excluded.owner_alliance_id, notes = excluded.notes,
             gone_at = excluded.gone_at, updated_at = excluded.updated_at,
             updated_by = excluded.updated_by",
        structure.id,
        map_id,
        structure.structure_id,
        structure.solar_system_id,
        structure.type_id,
        structure.name,
        structure.owner_corporation_id,
        structure.owner_alliance_id,
        structure.notes,
        structure.gone_at,
        structure.created_at,
        structure.created_by,
        structure.updated_at,
        structure.updated_by,
    )
    .execute(&mut **tx)
    .await;
    match restored {
        Ok(_) => {}
        // Removed, then shared again: the new entry stands.
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => {
            return Err(MapError::Conflict(
                "the map already has this structure".into(),
            ));
        }
        Err(err) => return Err(err.into()),
    }
    let label = label(tx, structure.id).await?;
    let inverse = match before {
        Some(before) => MapCommand::RestoreMapStructure(RestoreMapStructure {
            map_id,
            structure: before,
        }),
        None => MapCommand::RemoveMapStructure(RemoveMapStructure {
            map_id,
            id: structure.id,
        }),
    };
    let effect = Effect::new(
        "structures.restored",
        format!("put back {label}"),
        CommandOutput::None,
    )
    .undo_with(inverse);
    announced(tx, map_id, effect).await
}

/// Write one down by hand. Member+. Returns its id.
pub async fn add(pool: &PgPool, actor: Actor, map_id: i64, fields: StructureFields) -> Result<i64> {
    let id = run(
        pool,
        actor,
        AddMapStructure {
            map_id,
            structure_id: None,
            fields,
        },
    )
    .await?;
    Ok(i64::try_from(id).unwrap_or_default())
}

/// Let a map know that the actor's characters have items in a structure, and write the
/// structure down if it is not yet. Member+. Returns the entry's id.
pub async fn seed(pool: &PgPool, actor: Actor, map_id: i64, structure_id: i64) -> Result<i64> {
    super::access::require_role(pool, map_id, actor.user_id, super::Role::Member).await?;
    let shared = sqlx::query!(
        "insert into map_structure_seeds (map_id, structure_id, character_id)
         select map_root($1), a.structure_id, a.character_id
         from asset_structures a
         join characters c on c.id = a.character_id
         where a.structure_id = $2 and c.user_id = $3
         -- A no-op, so that sharing what is already shared still counts as found.
         on conflict (map_id, structure_id, character_id)
             do update set structure_id = excluded.structure_id",
        map_id,
        structure_id,
        actor.user_id,
    )
    .execute(pool)
    .await?;
    if shared.rows_affected() == 0 {
        return Err(MapError::NotFound);
    }
    learn(pool, map_id, structure_id, actor.user_id, None).await?;
    keep_shared(pool, map_id, structure_id).await?;
    let entry = async || {
        sqlx::query_scalar!(
            "select id from map_structures where map_id = map_root($1) and structure_id = $2",
            map_id,
            structure_id,
        )
        .fetch_optional(pool)
        .await
    };
    if let Some(id) = entry().await? {
        announce(pool, map_id).await?;
        return Ok(id);
    }
    let cmd = AddMapStructure {
        map_id,
        structure_id: Some(structure_id),
        fields: StructureFields::default(),
    };
    match run(pool, actor, cmd).await {
        Ok(id) => Ok(i64::try_from(id).unwrap_or_default()),
        // Somebody else shared it at the same moment.
        Err(MapError::Conflict(_)) => entry().await?.ok_or(MapError::NotFound),
        Err(err) => Err(err),
    }
}

/// Write down the structure a link from EVE names, and let the map know of the actor's items
/// in it, now or once they leave one there. `esi` is what it says to the actor's own
/// characters, if anything. Member+. Returns the entry's id, the one there already if the
/// map has it.
pub async fn add_linked(
    pool: &PgPool,
    actor: Actor,
    map_id: i64,
    structure_id: i64,
    mut fields: StructureFields,
    esi: Option<&Structure>,
) -> Result<i64> {
    super::access::require_role(pool, map_id, actor.user_id, super::Role::Member).await?;
    check_id(Some(structure_id))?;
    learn(pool, map_id, structure_id, actor.user_id, esi).await?;
    keep_shared(pool, map_id, structure_id).await?;
    leave_to_esi(pool, map_id, structure_id, &mut fields).await?;
    let existing = sqlx::query_scalar!(
        "select id from map_structures where map_id = map_root($1) and structure_id = $2",
        map_id,
        structure_id,
    )
    .fetch_optional(pool)
    .await?;
    let id = if let Some(id) = existing {
        id
    } else {
        let cmd = AddMapStructure {
            map_id,
            structure_id: Some(structure_id),
            fields,
        };
        i64::try_from(run(pool, actor, cmd).await?).unwrap_or_default()
    };
    watch_for(pool, actor, map_id, structure_id, esi).await?;
    Ok(id)
}

/// Write a public structure down. Says nothing about the actor's items, which [`seed`] does.
/// Member+. Returns the entry's id, the one there already if the map has it.
pub async fn add_public(
    pool: &PgPool,
    actor: Actor,
    map_id: i64,
    structure_id: i64,
) -> Result<i64> {
    super::access::require_role(pool, map_id, actor.user_id, super::Role::Member).await?;
    let found = sqlx::query!(
        r#"select (select id from map_structures
                   where map_id = map_root($1) and structure_id = $2) as entry,
                  exists(select 1 from public_structures
                         where id = $2 and name is not null) as "public!""#,
        map_id,
        structure_id,
    )
    .fetch_one(pool)
    .await?;
    if let Some(id) = found.entry {
        return Ok(id);
    }
    if !found.public {
        return Err(MapError::NotFound);
    }
    let cmd = AddMapStructure {
        map_id,
        structure_id: Some(structure_id),
        fields: StructureFields::default(),
    };
    Ok(i64::try_from(run(pool, actor, cmd).await?).unwrap_or_default())
}

/// Write something about a structure the map only knows of because members share all of
/// theirs. The map keeps what it was told about it from then on. Says nothing about the
/// actor's own items. Member+. Returns the entry's id.
pub async fn write_shared(
    pool: &PgPool,
    actor: Actor,
    map_id: i64,
    structure_id: i64,
    mut fields: StructureFields,
) -> Result<i64> {
    super::access::require_role(pool, map_id, actor.user_id, super::Role::Member).await?;
    let shared = sqlx::query_scalar!(
        r#"select exists(select 1 from map_asset_sharers sh
                         join asset_structures a on a.character_id = sh.character_id
                         where sh.map_id = map_root($1) and a.structure_id = $2) as "shared!""#,
        map_id,
        structure_id,
    )
    .fetch_one(pool)
    .await?;
    if !shared {
        return Err(MapError::NotFound);
    }
    keep_shared(pool, map_id, structure_id).await?;
    leave_to_esi(pool, map_id, structure_id, &mut fields).await?;
    let cmd = AddMapStructure {
        map_id,
        structure_id: Some(structure_id),
        fields,
    };
    Ok(i64::try_from(run(pool, actor, cmd).await?).unwrap_or_default())
}

/// Let the map know of whatever items the actor's characters have in the structure, or will.
/// For an entry that has just been given its id.
pub async fn watch_for(
    pool: &PgPool,
    actor: Actor,
    map_id: i64,
    structure_id: i64,
    esi: Option<&Structure>,
) -> Result<()> {
    sqlx::query!(
        "insert into map_structure_seeds (map_id, structure_id, character_id)
         select map_root($1), $2, id from characters where user_id = $3
         on conflict do nothing",
        map_id,
        structure_id,
        actor.user_id,
    )
    .execute(pool)
    .await?;
    learn(pool, map_id, structure_id, actor.user_id, esi).await?;
    announce(pool, map_id).await
}

/// Keep what ESI told the actor about a structure for this map: just now, or when it was last
/// asked for one of their characters with items there. What it told anybody else stays
/// theirs.
async fn learn(
    pool: &PgPool,
    map_id: i64,
    structure_id: i64,
    user_id: i64,
    esi: Option<&Structure>,
) -> Result<()> {
    if let Some(told) = esi {
        sqlx::query!(
            "insert into map_structure_facts
                 (map_id, structure_id, name, solar_system_id, type_id, owner_corporation_id,
                  described_at)
             values (map_root($1), $2, $3, (select id from solar_systems where id = $4),
                     (select id from types where id = $5),
                     (select id from corporations where id = $6), now())
             on conflict (map_id, structure_id) do update set
                 name = excluded.name, solar_system_id = excluded.solar_system_id,
                 type_id = excluded.type_id,
                 owner_corporation_id = excluded.owner_corporation_id,
                 described_at = excluded.described_at",
            map_id,
            structure_id,
            told.name,
            told.solar_system_id,
            told.type_id,
            told.owner_id,
        )
        .execute(pool)
        .await?;
        return Ok(());
    }
    sqlx::query!(
        r#"insert into map_structure_facts as f
               (map_id, structure_id, name, solar_system_id, type_id, owner_corporation_id,
                described_at)
           select map_root($1), a.structure_id, a.name, a.solar_system_id, a.type_id,
                  a.owner_corporation_id, a.described_at
           from asset_structures a
           join characters c on c.id = a.character_id
           where a.structure_id = $2 and c.user_id = $3
             and a.name is not null and a.described_at is not null
           order by a.described_at desc
           limit 1
           on conflict (map_id, structure_id) do update set
               name = excluded.name, solar_system_id = excluded.solar_system_id,
               type_id = excluded.type_id,
               owner_corporation_id = excluded.owner_corporation_id,
               described_at = excluded.described_at
           where excluded.described_at > f.described_at"#,
        map_id,
        structure_id,
        user_id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Keep what members who share all of their structures with the map were told about this one,
/// for an entry that outlasts their sharing.
async fn keep_shared(pool: &PgPool, map_id: i64, structure_id: i64) -> Result<()> {
    sqlx::query!(
        r#"insert into map_structure_facts as f
               (map_id, structure_id, name, solar_system_id, type_id, owner_corporation_id,
                described_at)
           select sh.map_id, a.structure_id, a.name, a.solar_system_id, a.type_id,
                  a.owner_corporation_id, a.described_at
           from map_asset_sharers sh
           join asset_structures a on a.character_id = sh.character_id
           where sh.map_id = map_root($1) and a.structure_id = $2
             and a.name is not null and a.described_at is not null
           order by a.described_at desc
           limit 1
           on conflict (map_id, structure_id) do update set
               name = excluded.name, solar_system_id = excluded.solar_system_id,
               type_id = excluded.type_id,
               owner_corporation_id = excluded.owner_corporation_id,
               described_at = excluded.described_at
           where excluded.described_at > f.described_at"#,
        map_id,
        structure_id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Leave out what only repeats ESI, so that a structure renamed later is not stuck with the
/// name its link had.
async fn leave_to_esi(
    pool: &PgPool,
    map_id: i64,
    structure_id: i64,
    fields: &mut StructureFields,
) -> Result<()> {
    let Some(facts) = sqlx::query!(
        r#"select name as "name!", solar_system_id, type_id, owner_corporation_id
           from (select name, solar_system_id, type_id, owner_corporation_id, described_at
                 from map_structure_facts where map_id = map_root($1) and structure_id = $2
                 union all
                 select name, solar_system_id, type_id, owner_corporation_id, described_at
                 from public_structures where id = $2 and name is not null) told
           order by described_at desc
           limit 1"#,
        map_id,
        structure_id,
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(());
    };
    if fields.name.as_ref() == Some(&facts.name) {
        fields.name = None;
    }
    if fields.solar_system_id == facts.solar_system_id {
        fields.solar_system_id = None;
    }
    if fields.type_id == facts.type_id {
        fields.type_id = None;
    }
    if fields.owner_id(OrganizationKind::Corporation) == facts.owner_corporation_id
        && facts.owner_corporation_id.is_some()
    {
        fields.owner = None;
    }
    Ok(())
}

/// Take back what [`seed`] shared. The entry stays: what was written about it is the map's.
/// Open to whoever shared it, whatever their role has become.
pub async fn unseed(pool: &PgPool, actor: Actor, map_id: i64, structure_id: i64) -> Result<()> {
    let removed = sqlx::query!(
        "delete from map_structure_seeds s
         using characters c
         where s.map_id = map_root($1) and s.structure_id = $2
           and c.id = s.character_id and c.user_id = $3",
        map_id,
        structure_id,
        actor.user_id,
    )
    .execute(pool)
    .await?;
    if removed.rows_affected() == 0 {
        return Err(MapError::NotFound);
    }
    announce(pool, map_id).await
}

/// Tell every tab that the structures it shows changed.
pub(super) async fn announce(pool: &PgPool, map_id: i64) -> Result<()> {
    for map_id in super::tabs::family_ids(pool, map_id).await? {
        crate::realtime::hub().publish(MapEvent::StructuresChanged { map_id });
    }
    Ok(())
}

text_enum! {
    /// What a pilot's items say about the structure they were left in.
    pub enum SightingState {
        /// They are there, so it is.
        Standing => "standing",
        /// The owner took them out, which says nothing either way.
        Moved => "moved",
        /// They went to asset safety: it was destroyed or unanchored.
        AssetSafety => "asset_safety",
        /// They are gone without having been moved. In wormhole space, where there is no
        /// asset safety, that is how a lost structure looks.
        Vanished => "vanished",
    }
}

/// What items left in a structure say about it, taken over every pilot who shares theirs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct Sighting {
    pub state: SightingState,
    /// The last time any of the items was seen there.
    pub last_seen_at: DateTime<Utc>,
    /// Since when none are.
    pub missing_at: Option<DateTime<Utc>>,
    /// How many characters have, or had, items there.
    pub characters: i64,
}

/// One character's view of one structure.
struct Trace {
    last_seen_at: DateTime<Utc>,
    missing_at: Option<DateTime<Utc>>,
    missing: Option<String>,
}

/// One pilot whose items are still there settles it. Otherwise the latest to lose theirs
/// knows best, except that taking them out is no news about the structure.
fn sighting(traces: &[Trace]) -> Option<Sighting> {
    let last_seen_at = traces.iter().map(|t| t.last_seen_at).max()?;
    let state = |t: &Trace| match t.missing.as_deref() {
        None => SightingState::Standing,
        Some(missing) => SightingState::from_db(missing).unwrap_or(SightingState::Moved),
    };
    let best = traces.iter().max_by_key(|t| {
        let rank = match state(t) {
            SightingState::Standing => 2,
            SightingState::AssetSafety | SightingState::Vanished => 1,
            SightingState::Moved => 0,
        };
        (rank, t.missing_at)
    })?;
    Some(Sighting {
        state: state(best),
        last_seen_at,
        missing_at: best.missing_at,
        characters: i64::try_from(traces.len()).unwrap_or(i64::MAX),
    })
}

/// Where a structure is on EVE's list of public ones, which is read once an hour.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct PublicListing {
    /// It was on the list the last time that was read. Otherwise it is gone or no longer
    /// public.
    pub listed: bool,
    /// When it was last seen on it.
    pub listed_at: DateTime<Utc>,
}

fn listing(listed_at: Option<DateTime<Utc>>, listed: Option<bool>) -> Option<PublicListing> {
    listed_at.map(|listed_at| PublicListing {
        listed: listed.unwrap_or_default(),
        listed_at,
    })
}

/// What ESI says about a structure: to everybody if it is public, and otherwise as far as it
/// told a member who shares theirs with this map.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct StructureFacts {
    pub name: Option<String>,
    pub solar_system_id: Option<i64>,
    pub type_id: Option<i64>,
    pub owner: Option<String>,
    pub owner_id: Option<i64>,
    pub owner_alliance: Option<String>,
    pub owner_alliance_id: Option<i64>,
    /// When ESI last said so.
    pub read_at: Option<DateTime<Utc>>,
    /// It says so to everybody.
    pub public: bool,
}

/// A structure the map has written down, or that a member shares along with all of theirs.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct KnownStructure {
    /// Null while nobody has written anything about it: then it is here for as long as
    /// somebody shares it, and `structure_id` is set.
    pub id: Option<i64>,
    pub structure_id: Option<i64>,
    /// Who owns it, as written by members or else as ESI says.
    pub owner: Option<Organization>,
    /// The owner is on this map, see [`friends`].
    pub friendly: bool,
    /// What members wrote. Where it is blank, `facts` fills in.
    pub fields: StructureFields,
    pub facts: StructureFacts,
    /// The system it is in, as written or as ESI has it.
    pub system: Option<SystemSearchResult>,
    /// The type, likewise.
    pub type_id: Option<i64>,
    pub type_name: Option<String>,
    pub sighting: Option<Sighting>,
    /// Left out for one that was never public.
    pub listing: Option<PublicListing>,
    /// Whether the viewer lets the map know of their items in it, also while there are none.
    pub shared_by_me: bool,
    pub gone_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<String>,
}

/// What pilots let the map know of their items, by structure, and the structures the viewer
/// is one of those pilots for.
async fn watchers(
    pool: &PgPool,
    map_id: i64,
    user_id: i64,
) -> Result<(HashMap<i64, Vec<Trace>>, HashSet<i64>)> {
    let mut traces: HashMap<i64, Vec<Trace>> = HashMap::new();
    let mut mine = HashSet::new();
    for r in sqlx::query!(
        r#"select w.structure_id as "structure_id!", a.last_seen_at as "last_seen_at?",
                  a.missing_at as "missing_at?", a.missing as "missing?",
                  coalesce(w.user_id = $2, false) as "mine!"
           from map_structure_watchers w
           left join asset_structures a on a.structure_id = w.structure_id
                                       and a.character_id = w.character_id
           where w.map_id = map_root($1)"#,
        map_id,
        user_id,
    )
    .fetch_all(pool)
    .await?
    {
        if r.mine {
            mine.insert(r.structure_id);
        }
        let Some(last_seen_at) = r.last_seen_at else {
            continue;
        };
        traces.entry(r.structure_id).or_default().push(Trace {
            last_seen_at,
            missing_at: r.missing_at,
            missing: r.missing,
        });
    }
    Ok((traces, mine))
}

/// The corporations and alliances that are on the map: the ones given access, and those of
/// the corporations and pilots given access. Only what the access list says, so a member's
/// other characters give nothing away.
async fn friends(pool: &PgPool, map_id: i64) -> Result<HashSet<i64>> {
    Ok(sqlx::query_scalar!(
        r#"select distinct f.id as "id!"
           from map_access_live a
           left join characters ch on a.subject_type = 'character' and ch.id = a.subject_id
           left join corporations co on co.id = coalesce(ch.corporation_id, a.subject_id)
           cross join lateral (
               values (co.id), (co.alliance_id),
                      (case when a.subject_type = 'alliance' then a.subject_id end)
           ) f (id)
           -- Being in the same NPC corporation makes nobody a friend.
           where a.map_id = map_root($1) and f.id >= 2000000"#,
        map_id,
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect())
}

fn is_friend(friends: &HashSet<i64>, owner: [Option<i64>; 2]) -> bool {
    owner.iter().flatten().any(|id| friends.contains(id))
}

fn organization(
    kind: OrganizationKind,
    named: Option<(i64, String)>,
    ticker: Option<String>,
    alliance: Option<(i64, String)>,
) -> Option<Organization> {
    let (id, name) = named?;
    let (alliance_id, alliance) = alliance.unzip();
    Some(Organization {
        kind,
        id,
        name,
        ticker: ticker.unwrap_or_default(),
        alliance_id,
        alliance,
    })
}

fn system_of(
    systems: &HashMap<i64, SystemSearchResult>,
    id: Option<i64>,
) -> Option<SystemSearchResult> {
    systems.get(&id?).cloned()
}

/// A line of [`list`], before what others know is added.
struct Entry {
    id: Option<i64>,
    structure_id: Option<i64>,
    solar_system_id: Option<i64>,
    type_id: Option<i64>,
    name: Option<String>,
    notes: Option<String>,
    owner_corporation_id: Option<i64>,
    owner_alliance_id: Option<i64>,
    owner_id: Option<i64>,
    owner: Option<String>,
    owner_ticker: Option<String>,
    owner_alliance: Option<i64>,
    owner_alliance_name: Option<String>,
    gone_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    created_by: Option<String>,
    updated_at: DateTime<Utc>,
    updated_by: Option<String>,
    esi_name: Option<String>,
    esi_system: Option<i64>,
    esi_type: Option<i64>,
    esi_at: Option<DateTime<Utc>>,
    corporation_id: Option<i64>,
    corporation: Option<String>,
    alliance_id: Option<i64>,
    alliance: Option<String>,
    kind_id: Option<i64>,
    kind: Option<String>,
    esi_public: Option<bool>,
    listed_at: Option<DateTime<Utc>>,
    listed: Option<bool>,
}

async fn entries(pool: &PgPool, map_id: i64) -> Result<Vec<Entry>> {
    Ok(sqlx::query_as!(
        Entry,
        r#"with entries as (
               select id, map_id, structure_id, solar_system_id, type_id, name, notes,
                      owner_corporation_id, owner_alliance_id, gone_at, created_at, created_by,
                      updated_at, updated_by
               from map_structures where map_id = map_root($1)
               union all
               select null, sh.map_id, a.structure_id, null, null, null, null, null, null, null,
                      max(a.last_seen_at), null, max(a.last_seen_at), null
               from map_asset_sharers sh
               join asset_structures a on a.character_id = sh.character_id
               where sh.map_id = map_root($1)
                 and not exists (select 1 from map_structures w
                                 where w.map_id = sh.map_id and w.structure_id = a.structure_id)
               group by sh.map_id, a.structure_id
           )
           select m.id as "id?", m.structure_id, m.solar_system_id, m.type_id, m.name, m.notes,
                  m.owner_corporation_id, m.owner_alliance_id,
                  ow.id as "owner_id?", ow.name as "owner?", ow.ticker as "owner_ticker?",
                  ow.alliance_id as "owner_alliance?", ow.alliance as "owner_alliance_name?",
                  m.gone_at, m.created_at as "created_at!", cb.name as "created_by?",
                  m.updated_at as "updated_at!", ub.name as "updated_by?",
                  s.name as "esi_name?", s.solar_system_id as "esi_system?",
                  s.type_id as "esi_type?", s.described_at as "esi_at?",
                  co.id as "corporation_id?", co.name as "corporation?",
                  al.id as "alliance_id?", al.name as "alliance?",
                  t.id as "kind_id?", t.name as "kind?",
                  s.public as "esi_public?", p.listed_at as "listed_at?",
                  p.listed_at = (select max(listed_at) from public_structures) as listed
           from entries m
           left join characters cb on cb.id = m.created_by
           left join characters ub on ub.id = m.updated_by
           left join public_structures p on p.id = m.structure_id
           -- Whoever was told last knows best.
           left join lateral (
               select name, solar_system_id, type_id, owner_corporation_id, described_at,
                      false as public
               from map_structure_facts
               where map_id = m.map_id and structure_id = m.structure_id
               union all
               select a.name, a.solar_system_id, a.type_id, a.owner_corporation_id,
                      a.described_at, false
               from map_asset_sharers sh
               join asset_structures a on a.character_id = sh.character_id
               where sh.map_id = m.map_id and a.structure_id = m.structure_id
                 and a.name is not null and a.described_at is not null
               union all
               select p.name, p.solar_system_id, p.type_id, p.owner_corporation_id,
                      p.described_at, true
               where p.name is not null
               order by described_at desc limit 1
           ) s on true
           left join corporations co on co.id = s.owner_corporation_id
           left join alliances al on al.id = co.alliance_id
           left join types t on t.id = coalesce(m.type_id, s.type_id)
           left join lateral (
               select c.id, c.name, c.ticker, c.alliance_id, a.name as alliance
               from corporations c left join alliances a on a.id = c.alliance_id
               where m.owner_alliance_id is null
                 and c.id = coalesce(m.owner_corporation_id, s.owner_corporation_id)
               union all
               select id, name, ticker, null, null from alliances where id = m.owner_alliance_id
           ) ow on true
           order by m.updated_at desc, m.id desc, m.structure_id"#,
        map_id,
    )
    .fetch_all(pool)
    .await?)
}

/// Every structure the map knows of, latest change first: the ones written down, and the rest
/// of what members share all of.
pub async fn list(pool: &PgPool, map_id: i64, user_id: i64) -> Result<Vec<KnownStructure>> {
    let rows = entries(pool, map_id).await?;
    let (traces, mine) = watchers(pool, map_id, user_id).await?;
    let friends = friends(pool, map_id).await?;
    let ids = rows.iter().map(|r| r.solar_system_id.or(r.esi_system));
    let systems = systems_by_id(pool, ids).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let known = r.structure_id.and_then(|id| traces.get(&id));
            let written = written_owner(r.owner_corporation_id, r.owner_alliance_id);
            KnownStructure {
                id: r.id,
                structure_id: r.structure_id,
                system: system_of(&systems, r.solar_system_id.or(r.esi_system)),
                type_id: r.kind_id,
                type_name: r.kind,
                friendly: is_friend(&friends, [r.owner_id, r.owner_alliance]),
                owner: organization(
                    // What ESI says is always a corporation.
                    written.map_or(OrganizationKind::Corporation, |o| o.kind),
                    r.owner_id.zip(r.owner),
                    r.owner_ticker,
                    r.owner_alliance.zip(r.owner_alliance_name),
                ),
                sighting: known.and_then(|traces| sighting(traces)),
                listing: listing(r.listed_at, r.listed),
                shared_by_me: r.structure_id.is_some_and(|id| mine.contains(&id)),
                fields: StructureFields {
                    solar_system_id: r.solar_system_id,
                    type_id: r.type_id,
                    name: r.name,
                    owner: written,
                    notes: r.notes,
                    gone: r.gone_at.is_some(),
                },
                facts: StructureFacts {
                    name: r.esi_name,
                    solar_system_id: r.esi_system,
                    type_id: r.esi_type,
                    owner: r.corporation,
                    owner_id: r.corporation_id,
                    owner_alliance: r.alliance,
                    owner_alliance_id: r.alliance_id,
                    read_at: r.esi_at,
                    public: r.esi_public.unwrap_or_default(),
                },
                gone_at: r.gone_at,
                created_at: r.created_at,
                created_by: r.created_by,
                updated_at: r.updated_at,
                updated_by: r.updated_by,
            }
        })
        .collect())
}

fn written_owner(corporation: Option<i64>, alliance: Option<i64>) -> Option<OrganizationRef> {
    let of = |kind| move |id| OrganizationRef { kind, id };
    corporation
        .map(of(OrganizationKind::Corporation))
        .or(alliance.map(of(OrganizationKind::Alliance)))
}

async fn systems_by_id(
    pool: &PgPool,
    ids: impl Iterator<Item = Option<i64>>,
) -> Result<HashMap<i64, SystemSearchResult>> {
    let ids: Vec<i64> = ids.flatten().collect();
    Ok(systems_for(pool, &ids)
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect())
}

/// One of the viewer's characters, and whether its items are read.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AssetReader {
    pub character_id: i64,
    pub name: String,
    /// It granted the asset permission.
    pub reads_assets: bool,
    /// It granted the structure names permission, without which its structures stay
    /// nameless.
    pub reads_names: bool,
    pub read_at: Option<DateTime<Utc>>,
}

/// A structure the viewer has, or had, items in.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AssetStructure {
    pub structure_id: i64,
    /// What this map wrote down about it, or else what ESI says. So are the system, the type
    /// and the owner.
    pub name: Option<String>,
    pub system: Option<SystemSearchResult>,
    pub type_id: Option<i64>,
    pub type_name: Option<String>,
    pub owner: Option<String>,
    pub sighting: Sighting,
    /// Left out for one that was never public.
    pub listing: Option<PublicListing>,
    pub first_seen_at: DateTime<Utc>,
    /// The viewer's characters with items there.
    pub characters: Vec<String>,
    /// Whether it is on this map's list through the viewer, by itself or with all of theirs.
    pub shared: bool,
    /// The map's entry for it, when there is one.
    pub map_structure_id: Option<i64>,
}

/// What only the viewer sees: where their own items are.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct MyAssetStructures {
    pub characters: Vec<AssetReader>,
    pub structures: Vec<AssetStructure>,
}

async fn asset_readers(pool: &PgPool, user_id: i64) -> Result<Vec<AssetReader>> {
    use crate::esi::Scope;
    Ok(sqlx::query_as!(
        AssetReader,
        r#"select c.id as character_id, c.name,
                  coalesce(bool_or(s.name = $2), false) as "reads_assets!",
                  coalesce(bool_or(s.name = $3), false) as "reads_names!",
                  r.read_at as "read_at?"
           from characters c
           left join esi_tokens t on t.character_id = c.id and t.rejected_at is null
           left join esi_token_scopes ts on ts.token_id = t.id
           left join esi_scopes s on s.id = ts.scope_id
           left join asset_reads r on r.character_id = c.id
           where c.user_id = $1
           group by c.id, c.name, r.read_at
           order by c.name"#,
        user_id,
        Scope::ReadAssets.as_str(),
        Scope::ReadStructures.as_str(),
    )
    .fetch_all(pool)
    .await?)
}

/// The structures the user's characters have items in, for them alone.
pub async fn mine(pool: &PgPool, map_id: i64, user_id: i64) -> Result<MyAssetStructures> {
    let rows = sqlx::query!(
        r#"select a.structure_id, a.first_seen_at, a.last_seen_at, a.missing_at, a.missing,
                  c.name as character,
                  (sd.character_id is not null and m.id is not null)
                      or sh.character_id is not null as "shared!",
                  m.id as "map_structure_id?",
                  coalesce(m.name, s.name, f.name, p.name) as name,
                  coalesce(m.solar_system_id, s.solar_system_id, f.solar_system_id,
                           p.solar_system_id) as solar_system_id,
                  t.id as "type_id?", t.name as "type_name?",
                  coalesce(al.name, co.name) as owner,
                  p.listed_at as "listed_at?",
                  p.listed_at = (select max(listed_at) from public_structures) as listed
           from asset_structures a
           join characters c on c.id = a.character_id
           left join map_structure_seeds sd on sd.map_id = map_root($1)
                and sd.structure_id = a.structure_id and sd.character_id = a.character_id
           left join map_asset_sharers sh on sh.map_id = map_root($1)
                and sh.character_id = a.character_id
           left join map_structures m on m.map_id = map_root($1)
                and m.structure_id = a.structure_id
           left join map_structure_facts f on f.map_id = m.map_id
                and f.structure_id = m.structure_id
           left join public_structures p on p.id = a.structure_id
           -- What ESI told any of the viewer's characters, but nobody else's.
           left join lateral (
               select o.name, o.solar_system_id, o.type_id, o.owner_corporation_id
               from asset_structures o
               join characters oc on oc.id = o.character_id
               where oc.user_id = $2 and o.structure_id = a.structure_id
                 and o.name is not null
               order by o.described_at desc
               limit 1
           ) s on true
           left join types t on t.id = coalesce(m.type_id, s.type_id, f.type_id, p.type_id)
           left join alliances al on al.id = m.owner_alliance_id
           left join corporations co
                on co.id = coalesce(m.owner_corporation_id, s.owner_corporation_id,
                                    f.owner_corporation_id, p.owner_corporation_id)
           where c.user_id = $2
           order by coalesce(m.name, s.name, f.name, p.name) nulls last, a.structure_id, c.name"#,
        map_id,
        user_id,
    )
    .fetch_all(pool)
    .await?;
    let systems = systems_by_id(pool, rows.iter().map(|r| r.solar_system_id)).await?;

    // The rows of one structure are next to each other, one per character.
    let mut structures = Vec::new();
    for group in rows.chunk_by(|a, b| a.structure_id == b.structure_id) {
        let traces: Vec<Trace> = group
            .iter()
            .map(|r| Trace {
                last_seen_at: r.last_seen_at,
                missing_at: r.missing_at,
                missing: r.missing.clone(),
            })
            .collect();
        let (Some(first), Some(sighting)) = (group.first(), sighting(&traces)) else {
            continue;
        };
        structures.push(AssetStructure {
            structure_id: first.structure_id,
            name: first.name.clone(),
            system: system_of(&systems, first.solar_system_id),
            type_id: first.type_id,
            type_name: first.type_name.clone(),
            owner: first.owner.clone(),
            sighting,
            listing: listing(first.listed_at, first.listed),
            first_seen_at: group
                .iter()
                .map(|r| r.first_seen_at)
                .min()
                .unwrap_or(first.first_seen_at),
            characters: group.iter().map(|r| r.character.clone()).collect(),
            shared: group.iter().any(|r| r.shared),
            map_structure_id: first.map_structure_id,
        });
    }
    Ok(MyAssetStructures {
        characters: asset_readers(pool, user_id).await?,
        structures,
    })
}

/// A structure anybody may dock at, as EVE lists them.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct PublicStructure {
    pub structure_id: i64,
    pub name: String,
    pub system: Option<SystemSearchResult>,
    pub type_id: Option<i64>,
    pub type_name: Option<String>,
    pub owner: Option<Organization>,
    /// The owner is on this map, see [`friends`].
    pub friendly: bool,
    /// When ESI last described it.
    pub read_at: Option<DateTime<Utc>>,
    /// The map's entry for it, when there is one.
    pub map_structure_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct PublicStructures {
    /// When EVE's list was last read. Left out before the first time.
    pub listed_at: Option<DateTime<Utc>>,
    pub structures: Vec<PublicStructure>,
}

/// Which of the public structures to read.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PublicQuery {
    /// Only those in this system.
    pub solar_system_id: Option<i64>,
}

/// The structures on EVE's public list that ESI has described, by name.
pub async fn public(pool: &PgPool, map_id: i64, query: &PublicQuery) -> Result<PublicStructures> {
    let rows = sqlx::query!(
        r#"select p.id, p.name as "name!", p.solar_system_id, p.described_at, p.listed_at,
                  t.id as "type_id?", t.name as "type_name?", m.id as "map_structure_id?",
                  co.id as "owner_id?", co.name as "owner?", co.ticker as "ticker?",
                  al.id as "alliance_id?", al.name as "alliance?"
           from public_structures p
           left join types t on t.id = p.type_id
           left join corporations co on co.id = p.owner_corporation_id
           left join alliances al on al.id = co.alliance_id
           left join map_structures m on m.map_id = map_root($1) and m.structure_id = p.id
           where p.name is not null
             and p.listed_at = (select max(listed_at) from public_structures)
             and ($2::bigint is null or p.solar_system_id = $2)
           order by p.name, p.id"#,
        map_id,
        query.solar_system_id,
    )
    .fetch_all(pool)
    .await?;
    let friends = friends(pool, map_id).await?;
    let systems = systems_by_id(pool, rows.iter().map(|r| r.solar_system_id)).await?;
    Ok(PublicStructures {
        listed_at: rows.first().map(|r| r.listed_at),
        structures: rows
            .into_iter()
            .map(|r| PublicStructure {
                structure_id: r.id,
                name: r.name,
                system: system_of(&systems, r.solar_system_id),
                type_id: r.type_id,
                type_name: r.type_name,
                friendly: is_friend(&friends, [r.owner_id, r.alliance_id]),
                owner: organization(
                    OrganizationKind::Corporation,
                    r.owner_id.zip(r.owner),
                    r.ticker,
                    r.alliance_id.zip(r.alliance),
                ),
                read_at: r.described_at,
                map_structure_id: r.map_structure_id,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(hours_ago: i64, missing: Option<&str>) -> Trace {
        let now = DateTime::from_timestamp(1_800_000_000, 0).expect("a valid timestamp");
        let at = now - chrono::Duration::hours(hours_ago);
        Trace {
            last_seen_at: at,
            missing_at: missing.map(|_| at + chrono::Duration::hours(1)),
            missing: missing.map(str::to_string),
        }
    }

    fn state(traces: &[Trace]) -> Option<SightingState> {
        sighting(traces).map(|s| s.state)
    }

    #[test]
    fn one_pilot_still_in_there_settles_it() {
        let traces = [trace(1, Some("vanished")), trace(9, None)];
        assert_eq!(state(&traces), Some(SightingState::Standing));
        assert_eq!(state(&[]), None);
    }

    #[test]
    fn taking_items_out_says_less_than_losing_them() {
        let traces = [trace(1, Some("moved")), trace(9, Some("asset_safety"))];
        assert_eq!(state(&traces), Some(SightingState::AssetSafety));
        assert_eq!(
            state(&[trace(1, Some("moved"))]),
            Some(SightingState::Moved)
        );
    }
}
