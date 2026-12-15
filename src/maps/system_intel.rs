//! Writing what a map knows about a solar system by the system itself, for one the tab in
//! view does not draw. A system it does draw goes through the commands of its node
//! ([`SetStatus`] and the rest), so the history and the alerts see one kind of change
//! however it was made.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::command::{CommandOutput, Effect, MapCommand, Tx, run};
use super::error::{MapError, Result};
use super::solar_system::{
    SetCallout, SetNotes, SetOccupier, SetStatus, StoredCallout, StoredNotes, apply_set_callout,
    apply_set_notes, apply_set_occupier, apply_set_status, stamped_callout, stamped_notes,
    still_expected,
};
use super::{Actor, SystemStatus};
use crate::realtime::MapEvent;

/// The one thing about a system to change.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[serde(tag = "field", rename_all = "snake_case")]
#[ts(export)]
pub enum IntelEdit {
    Status {
        status: SystemStatus,
    },
    /// Who lives there, free text. `null` or blank clears it.
    Occupier {
        occupier: Option<String>,
    },
    /// The notes, markdown. `expected` is what the editor last read, `null` for none: when
    /// it is no longer what is stored, someone else saved in between and this is a 409.
    Notes {
        notes: Option<String>,
        expected: Option<String>,
    },
    /// One line, at most 100 characters, and the minutes until it lapses. `null` or blank
    /// clears it; without minutes it stands until somebody does.
    Callout {
        callout: Option<String>,
        expires_in_minutes: Option<i32>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SetSystemIntel {
    pub map_id: i64,
    pub solar_system_id: i64,
    pub edit: IntelEdit,
}

/// One field of a system's intel as its row holds it, authors and times included.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case")]
pub enum StoredIntel {
    Status { status: SystemStatus },
    Occupier { occupier: Option<String> },
    Notes { notes: Option<StoredNotes> },
    Callout { callout: Option<StoredCallout> },
}

/// Put one field back exactly as it was. Internal, the inverse of [`SetSystemIntel`] and of
/// itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreSystemIntel {
    pub map_id: i64,
    pub solar_system_id: i64,
    pub intel: StoredIntel,
}

/// Change one thing the map knows about a solar system, on the map or not. Member+.
pub async fn set_system_intel(pool: &PgPool, actor: Actor, cmd: SetSystemIntel) -> Result<()> {
    run(pool, actor, cmd).await
}

pub(super) async fn apply_set_system_intel(tx: &mut Tx<'_>, cmd: SetSystemIntel) -> Result<Effect> {
    let SetSystemIntel {
        map_id,
        solar_system_id,
        edit,
    } = cmd;
    let edit = match edit {
        IntelEdit::Occupier { occupier } => IntelEdit::Occupier {
            occupier: occupier
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty()),
        },
        other => other,
    };
    let node = sqlx::query_scalar!(
        "select id from map_solar_systems where map_id = $1 and solar_system_id = $2",
        map_id,
        solar_system_id,
    )
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(node) = node {
        return set_on_node(tx, map_id, node, edit).await;
    }

    let before = Row::read(tx, map_id, solar_system_id).await?;
    let (kind, label, intel) = match edit {
        IntelEdit::Status { status } => (
            "systems.status",
            format!("set {} to {}", before.name, status.as_str()),
            StoredIntel::Status { status },
        ),
        IntelEdit::Occupier { occupier } => (
            "systems.occupier",
            match &occupier {
                Some(occupier) => format!("set the occupier of {} to {occupier}", before.name),
                None => format!("cleared the occupier of {}", before.name),
            },
            StoredIntel::Occupier { occupier },
        ),
        IntelEdit::Notes { notes, expected } => {
            still_expected(before.notes.as_ref(), expected.as_deref())?;
            let notes = stamped_notes(tx, before.notes.as_ref(), notes.as_deref()).await?;
            (
                "systems.notes",
                format!("edited the notes on {}", before.name),
                StoredIntel::Notes { notes },
            )
        }
        IntelEdit::Callout {
            callout,
            expires_in_minutes,
        } => {
            let callout = stamped_callout(tx, callout.as_deref(), expires_in_minutes).await?;
            let (kind, label) = match &callout {
                Some(c) => (
                    "systems.callout",
                    format!("called out on {}: {}", before.name, c.text),
                ),
                None => (
                    "systems.callout_cleared",
                    format!("cleared the callout on {}", before.name),
                ),
            };
            (kind, label, StoredIntel::Callout { callout })
        }
    };
    change(tx, map_id, solar_system_id, before, intel, kind, label).await
}

pub(super) async fn apply_restore_system_intel(
    tx: &mut Tx<'_>,
    cmd: RestoreSystemIntel,
) -> Result<Effect> {
    let before = Row::read(tx, cmd.map_id, cmd.solar_system_id).await?;
    let label = format!("put back intel on {}", before.name);
    change(
        tx,
        cmd.map_id,
        cmd.solar_system_id,
        before,
        cmd.intel,
        "systems.intel_restored",
        label,
    )
    .await
}

/// The same edit as the command of the node that draws the system.
async fn set_on_node(
    tx: &mut Tx<'_>,
    map_id: i64,
    map_solar_system_id: i64,
    edit: IntelEdit,
) -> Result<Effect> {
    match edit {
        IntelEdit::Status { status } => {
            let cmd = SetStatus {
                map_id,
                map_solar_system_id,
                status,
            };
            apply_set_status(tx, cmd).await
        }
        IntelEdit::Occupier { occupier } => {
            let cmd = SetOccupier {
                map_id,
                map_solar_system_id,
                occupier,
            };
            apply_set_occupier(tx, cmd).await
        }
        IntelEdit::Notes { notes, expected } => {
            let cmd = SetNotes {
                map_id,
                map_solar_system_id,
                notes,
                expected: Some(expected),
            };
            apply_set_notes(tx, cmd).await
        }
        IntelEdit::Callout {
            callout,
            expires_in_minutes,
        } => {
            let cmd = SetCallout {
                map_id,
                map_solar_system_id,
                callout,
                expires_in_minutes,
            };
            apply_set_callout(tx, cmd).await
        }
    }
}

/// Everything a map has on one system, and the system's name for the history.
struct Row {
    name: String,
    status: SystemStatus,
    occupier: Option<String>,
    notes: Option<StoredNotes>,
    callout: Option<StoredCallout>,
}

impl Row {
    async fn read(tx: &mut Tx<'_>, map_id: i64, solar_system_id: i64) -> Result<Self> {
        let row = sqlx::query!(
            r#"select s.name, coalesce(d.status, 'unknown') as "status!: SystemStatus",
                      d.occupying_group as "occupying_group?", d.notes as "notes?",
                      d.notes_created_at as "created_at?", d.notes_created_by as "created_by?",
                      d.notes_updated_at as "updated_at?", d.notes_updated_by as "updated_by?",
                      co.text as "callout?", co.set_at as "set_at?", co.set_by_id as "set_by?",
                      co.expires_at as "expires_at?"
               from solar_systems s
               left join map_systems d
                   on d.map_id = map_root($1) and d.solar_system_id = s.id
               left join map_system_callouts co
                   on co.map_id = map_root($1) and co.solar_system_id = s.id
               where s.id = $2"#,
            map_id,
            solar_system_id,
        )
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(MapError::NotFound)?;
        Ok(Self {
            name: row.name,
            status: row.status,
            occupier: row.occupying_group,
            notes: row
                .notes
                .filter(|text| !text.is_empty())
                .map(|text| StoredNotes {
                    text,
                    created_at: row.created_at,
                    created_by: row.created_by,
                    updated_at: row.updated_at,
                    updated_by: row.updated_by,
                }),
            callout: row
                .callout
                .zip(row.set_at)
                .map(|(text, set_at)| StoredCallout {
                    text,
                    set_at,
                    set_by: row.set_by,
                    expires_at: row.expires_at,
                }),
        })
    }

    /// Put `intel` in, and hand back what its field held.
    fn replace(&mut self, intel: StoredIntel) -> StoredIntel {
        match intel {
            StoredIntel::Status { status } => StoredIntel::Status {
                status: std::mem::replace(&mut self.status, status),
            },
            StoredIntel::Occupier { occupier } => StoredIntel::Occupier {
                occupier: std::mem::replace(&mut self.occupier, occupier),
            },
            StoredIntel::Notes { notes } => StoredIntel::Notes {
                notes: std::mem::replace(&mut self.notes, notes),
            },
            StoredIntel::Callout { callout } => StoredIntel::Callout {
                callout: std::mem::replace(&mut self.callout, callout),
            },
        }
    }

    async fn write(&self, tx: &mut Tx<'_>, map_id: i64, solar_system_id: i64) -> Result<()> {
        let notes = self.notes.as_ref();
        let callout = self.callout.as_ref();
        #[expect(
            clippy::as_conversions,
            reason = "sqlx's `as` type override for a typed parameter, not a value conversion"
        )]
        sqlx::query!(
            "insert into map_systems
                 (map_id, solar_system_id, status, occupying_group,
                  notes, notes_created_at, notes_created_by, notes_updated_at, notes_updated_by,
                  callout, callout_at, callout_by, callout_expires_at)
             -- A character deleted since cannot be named by what is put back.
             values (map_root($1), $2, $3, $4,
                     $5, $6, (select id from characters where id = $7),
                     $8, (select id from characters where id = $9),
                     $10, $11, (select id from characters where id = $12), $13)
             on conflict (map_id, solar_system_id) do update set
                 status = excluded.status,
                 occupying_group = excluded.occupying_group,
                 notes = excluded.notes,
                 notes_created_at = excluded.notes_created_at,
                 notes_created_by = excluded.notes_created_by,
                 notes_updated_at = excluded.notes_updated_at,
                 notes_updated_by = excluded.notes_updated_by,
                 callout = excluded.callout,
                 callout_at = excluded.callout_at,
                 callout_by = excluded.callout_by,
                 callout_expires_at = excluded.callout_expires_at,
                 updated_at = now()",
            map_id,
            solar_system_id,
            self.status as SystemStatus,
            self.occupier,
            notes.map(|n| n.text.as_str()),
            notes.and_then(|n| n.created_at),
            notes.and_then(|n| n.created_by),
            notes.and_then(|n| n.updated_at),
            notes.and_then(|n| n.updated_by),
            callout.map(|c| c.text.as_str()),
            callout.map(|c| c.set_at),
            callout.and_then(|c| c.set_by),
            callout.and_then(|c| c.expires_at),
        )
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

/// Write one field over the row as read, undone by putting back what it held.
async fn change(
    tx: &mut Tx<'_>,
    map_id: i64,
    solar_system_id: i64,
    mut row: Row,
    intel: StoredIntel,
    kind: &'static str,
    label: String,
) -> Result<Effect> {
    let before = row.replace(intel);
    row.write(tx, map_id, solar_system_id).await?;
    // No node here to name in an event, and the other tabs may draw the system: each is
    // told that anything may have moved.
    let mut tabs = super::tabs::other_tabs(tx, map_id).await?;
    tabs.push(map_id);
    Ok(Effect::new(kind, label, CommandOutput::None)
        .undo_with(MapCommand::RestoreSystemIntel(RestoreSystemIntel {
            map_id,
            solar_system_id,
            intel: before,
        }))
        .emit_all(
            tabs.into_iter()
                .map(|map_id| MapEvent::HistoryChanged { map_id }),
        ))
}
