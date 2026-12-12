//! "Tell me what people do on the map."
//!
//! An alert over the map's own journal: a callout set or cleared, a rally point set, a
//! system marked hostile. Every change a member makes is written to `map_events` in the
//! transaction that makes it, so when a system's details change this reads what was just
//! journalled and posts the entries an alert asked for. The journal row's id is the
//! occasion: undo and redo move the cursor without writing a row, and so say nothing.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;

use super::delivery::{Embed, Field};
use super::{Alert, Outgoing};
use crate::maps::SystemStatus;

/// A callout went up.
const CALLOUT_COLOR: u32 = 0x38_bd_f8;
/// A rally point, the pink the map draws it in.
const RALLY_COLOR: u32 = 0xec_48_99;
/// Somebody marked a system hostile.
const HOSTILE_COLOR: u32 = 0xd7_30_00;
/// Nothing to act on: a callout came down, a system was marked anything but hostile.
const ROUTINE_COLOR: u32 = 0x5b_8d_b8;

/// The journal kinds this reads. Everything else a map records is passed over in SQL.
const JOURNAL_KINDS: [&str; 4] = [
    "systems.callout",
    "systems.callout_cleared",
    "systems.rally",
    "systems.status",
];

crate::maps::text_enum! {
    /// Something a member did on the map that an activity alert can speak about.
    pub enum ActivityEvent {
        CalloutSet => "callout_set",
        CalloutCleared => "callout_cleared",
        RallySet => "rally_set",
        StatusHostile => "status_hostile",
        StatusActive => "status_active",
        StatusFriendly => "status_friendly",
        StatusUnscanned => "status_unscanned",
        StatusEmpty => "status_empty",
        StatusUnknown => "status_unknown",
    }
}

impl ActivityEvent {
    /// What an alert speaks about when nobody chose: the things worth interrupting
    /// somebody for.
    pub fn by_default(self) -> bool {
        matches!(
            self,
            ActivityEvent::CalloutSet | ActivityEvent::RallySet | ActivityEvent::StatusHostile
        )
    }

    fn of_status(status: SystemStatus) -> ActivityEvent {
        match status {
            SystemStatus::Hostile => ActivityEvent::StatusHostile,
            SystemStatus::Active => ActivityEvent::StatusActive,
            SystemStatus::Friendly => ActivityEvent::StatusFriendly,
            SystemStatus::Unscanned => ActivityEvent::StatusUnscanned,
            SystemStatus::Empty => ActivityEvent::StatusEmpty,
            SystemStatus::Unknown => ActivityEvent::StatusUnknown,
        }
    }
}

/// The choices the Discord command offers, where an option takes one value: what it is
/// called, the value it sends, and the events it stands for. Empty is the usual set. Any
/// other combination is made on the alerts page.
pub const PRESETS: [(&str, &str, &[ActivityEvent]); 6] = [
    ("Callouts, rally points and hostile systems", "usual", &[]),
    (
        "A callout is set",
        "callout_set",
        &[ActivityEvent::CalloutSet],
    ),
    (
        "A callout is cleared",
        "callout_cleared",
        &[ActivityEvent::CalloutCleared],
    ),
    (
        "A rally point is set",
        "rally_set",
        &[ActivityEvent::RallySet],
    ),
    (
        "A system is marked hostile",
        "status_hostile",
        &[ActivityEvent::StatusHostile],
    ),
    (
        "A system's status changes",
        "status",
        &[
            ActivityEvent::StatusHostile,
            ActivityEvent::StatusActive,
            ActivityEvent::StatusFriendly,
            ActivityEvent::StatusUnscanned,
            ActivityEvent::StatusEmpty,
            ActivityEvent::StatusUnknown,
        ],
    ),
];

/// The events a preset stands for, by the value the command sent.
pub fn preset(value: &str) -> Option<&'static [ActivityEvent]> {
    PRESETS
        .iter()
        .find(|(_, v, _)| *v == value)
        .map(|(_, _, events)| *events)
}

/// The stored choice of events. One we no longer know is dropped rather than failing the
/// alert; none left means the usual set, as if never chosen.
pub fn decode_events(stored: Option<Vec<String>>) -> Vec<ActivityEvent> {
    let mut events: Vec<ActivityEvent> = stored
        .unwrap_or_default()
        .iter()
        .filter_map(|event| ActivityEvent::from_db(event))
        .collect();
    events.sort_unstable();
    events.dedup();
    events
}

/// `None` for no choice, so the column stays null and follows the usual set.
pub fn encode_events(events: &[ActivityEvent]) -> Option<Vec<String>> {
    (!events.is_empty()).then(|| events.iter().map(|e| e.as_str().to_string()).collect())
}

fn wants(alert: &Alert, event: ActivityEvent) -> bool {
    if alert.activity_events.is_empty() {
        event.by_default()
    } else {
        alert.activity_events.contains(&event)
    }
}

/// What a journal entry turned out to say, with what the message needs beyond the system.
enum Happened {
    CalloutSet {
        text: String,
        expires_at: Option<DateTime<Utc>>,
    },
    CalloutCleared {
        text: String,
    },
    RallySet,
    Status {
        now: SystemStatus,
        before: Option<SystemStatus>,
    },
}

impl Happened {
    fn event(&self) -> ActivityEvent {
        match self {
            Happened::CalloutSet { .. } => ActivityEvent::CalloutSet,
            Happened::CalloutCleared { .. } => ActivityEvent::CalloutCleared,
            Happened::RallySet => ActivityEvent::RallySet,
            Happened::Status { now, .. } => ActivityEvent::of_status(*now),
        }
    }
}

/// The node a journal entry is about, as the message names it.
struct Node {
    /// The tab it is drawn on, which is where the link leads.
    map_id: i64,
    solar_system_id: i64,
    name: String,
    alias: Option<String>,
    status: SystemStatus,
    is_rally: bool,
    callout: Option<String>,
    callout_at: Option<DateTime<Utc>>,
    callout_expires_at: Option<DateTime<Utc>>,
}

impl Node {
    fn label(&self) -> String {
        match &self.alias {
            Some(alias) => format!("{} ({})", plain(alias), self.name),
            None => self.name.clone(),
        }
    }
}

/// Offer what was journalled on a map in the last `secs` seconds to its activity alerts,
/// and claim the entries that fire. `map_id` is the map itself, not a tab of it.
pub async fn evaluate(
    pool: &PgPool,
    alerts: &[Alert],
    map_id: i64,
    secs: f64,
    public_url: &str,
) -> Vec<Outgoing> {
    let kinds: Vec<String> = JOURNAL_KINDS.iter().map(ToString::to_string).collect();
    let entries = sqlx::query!(
        r#"select e.id, e.map_id, e.kind, e.created_at, e.inverse,
                  ch.name as "actor?"
           from map_events e
           left join characters ch on ch.id = e.character_id
           where e.map_id in (select id from maps where coalesce(parent_id, id) = $1)
             and e.kind = any($2)
             and e.created_at > now() - make_interval(secs => $3)
           order by e.id"#,
        map_id,
        &kinds,
        secs,
    )
    .fetch_all(pool)
    .await;
    let entries = match entries {
        Ok(entries) => entries,
        Err(err) => {
            tracing::error!("alerts: could not read the journal of map {map_id}: {err}");
            return Vec::new();
        }
    };

    // A status is read off the system as it stands, so of two entries for one system only
    // the last can say what it was set to.
    let last_status: std::collections::HashMap<(i64, i64), i64> = entries
        .iter()
        .filter(|entry| entry.kind == "systems.status")
        .filter_map(|entry| {
            let placement = placement_of(&entry.kind, entry.inverse.as_ref()?)?;
            Some(((entry.map_id, placement), entry.id))
        })
        .collect();

    let mut out = Vec::new();
    for entry in &entries {
        let Some(inverse) = entry.inverse.as_ref() else {
            continue;
        };
        let Some(placement) = placement_of(&entry.kind, inverse) else {
            continue;
        };
        if entry.kind == "systems.status"
            && last_status.get(&(entry.map_id, placement)) != Some(&entry.id)
        {
            continue;
        }
        let Some(node) = node(pool, entry.map_id, placement).await else {
            continue;
        };
        let Some(happened) = read(&entry.kind, inverse, &node, entry.created_at) else {
            continue;
        };
        for alert in alerts.iter().filter(|a| wants(a, happened.event())) {
            let key = format!("activity:{}", entry.id);
            if !super::claim(pool, alert.id, &key).await {
                continue;
            }
            out.push(Outgoing {
                alert: alert.clone(),
                key,
                embed: embed(
                    &happened,
                    &node,
                    entry.actor.as_deref(),
                    entry.created_at,
                    public_url,
                ),
            });
        }
    }
    out
}

/// The command a journal entry stores as its undo, found by name. It sits at the top, or
/// inside a sequence when the change had more than one step to take back.
fn command<'a>(inverse: &'a Value, name: &str) -> Option<&'a Value> {
    if inverse.get("command").and_then(Value::as_str) == Some(name) {
        return Some(inverse);
    }
    inverse
        .get("steps")?
        .as_array()?
        .iter()
        .find_map(|step| command(step, name))
}

/// The placement an entry is about, from the command that undoes it.
fn placement_of(kind: &str, inverse: &Value) -> Option<i64> {
    match kind {
        "systems.callout" | "systems.callout_cleared" => {
            command(inverse, "restore_callout")?.get("map_solar_system_id")
        }
        // The first mark is the system the rally point was set or cleared on; the rest
        // are the ones it pushed out.
        "systems.rally" => command(inverse, "restore_rallies")?
            .get("marks")?
            .get(0)?
            .get("map_solar_system_id"),
        "systems.status" => command(inverse, "set_status")?.get("map_solar_system_id"),
        _ => None,
    }?
    .as_i64()
}

async fn node(pool: &PgPool, map_id: i64, map_solar_system_id: i64) -> Option<Node> {
    let row = sqlx::query!(
        r#"select mss.solar_system_id as "solar_system_id!", ss.name, mss.alias, mss.is_rally,
                  coalesce(d.status, 'unknown') as "status!: SystemStatus",
                  co.text as "callout?", co.set_at as "callout_at?",
                  co.expires_at as "callout_expires_at?"
           from map_solar_systems mss
           join solar_systems ss on ss.id = mss.solar_system_id
           left join map_systems d
               on d.map_id = map_root($1) and d.solar_system_id = mss.solar_system_id
           left join map_system_callouts co
               on co.map_id = d.map_id and co.solar_system_id = d.solar_system_id
           where mss.id = $2 and mss.map_id = $1"#,
        map_id,
        map_solar_system_id,
    )
    .fetch_optional(pool)
    .await
    .ok()??;
    Some(Node {
        map_id,
        solar_system_id: row.solar_system_id,
        name: row.name,
        alias: row.alias,
        status: row.status,
        is_rally: row.is_rally,
        callout: row.callout,
        callout_at: row.callout_at,
        callout_expires_at: row.callout_expires_at,
    })
}

/// What an entry says happened, or `None` when it is not news: a callout already replaced
/// by a newer one (which has an entry of its own), a rally point taken away, a status set
/// to what it already was.
fn read(kind: &str, inverse: &Value, node: &Node, at: DateTime<Utc>) -> Option<Happened> {
    match kind {
        // The callout and its entry were written in one transaction, so they carry the
        // same time: that is how the one this entry set is told from a later one.
        "systems.callout" => (node.callout_at == Some(at)).then(|| Happened::CalloutSet {
            text: node.callout.clone().unwrap_or_default(),
            expires_at: node.callout_expires_at,
        }),
        // What was cleared is what the undo would put back. Clearing nothing is not news.
        "systems.callout_cleared" => {
            let text = command(inverse, "restore_callout")?
                .get("callout")?
                .get("text")?
                .as_str()?;
            Some(Happened::CalloutCleared {
                text: text.to_string(),
            })
        }
        "systems.rally" => {
            let was_rally = !command(inverse, "restore_rallies")?
                .get("marks")?
                .get(0)?
                .get("rallied_at")?
                .is_null();
            (!was_rally && node.is_rally).then_some(Happened::RallySet)
        }
        "systems.status" => {
            let before = command(inverse, "set_status")?
                .get("status")
                .and_then(Value::as_str)
                .and_then(SystemStatus::from_db);
            (before != Some(node.status)).then_some(Happened::Status {
                now: node.status,
                before,
            })
        }
        _ => None,
    }
}

/// Text somebody typed, with Discord's markdown taken out of it: a callout must not turn
/// into a masked link or a heading in somebody's channel.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '*' | '_' | '~' | '`' | '|' | '>' | '[' | ']' | '(' | ')' | '#'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn embed(
    happened: &Happened,
    node: &Node,
    actor: Option<&str>,
    at: DateTime<Utc>,
    public_url: &str,
) -> Embed {
    let label = node.label();
    let by = actor
        .map(|name| format!(" by **{name}**"))
        .unwrap_or_default();
    let mut fields = Vec::new();
    let (title, description, color) = match happened {
        Happened::CalloutSet { text, expires_at } => {
            if let Some(expires) = expires_at {
                let unix = expires.timestamp();
                fields.push(Field::inline("Stands until", format!("<t:{unix}:R>")));
            }
            (
                format!("Callout on {label}"),
                format!("**{}**\nCalled out{by}.", plain(text)),
                CALLOUT_COLOR,
            )
        }
        Happened::CalloutCleared { text } => (
            format!("Callout cleared on {label}"),
            format!("~~{}~~\nCleared{by}.", plain(text)),
            ROUTINE_COLOR,
        ),
        Happened::RallySet => (
            format!("Rally point on {label}"),
            format!("**{label}** is a rally point, set{by}."),
            RALLY_COLOR,
        ),
        Happened::Status { now, before } => {
            let was = before
                .map(|status| format!(" It was {}.", status.as_str()))
                .unwrap_or_default();
            (
                format!("{label} marked {}", now.as_str()),
                format!("**{label}** was marked **{}**{by}.{was}", now.as_str()),
                if *now == SystemStatus::Hostile {
                    HOSTILE_COLOR
                } else {
                    ROUTINE_COLOR
                },
            )
        }
    };
    Embed {
        title,
        url: Some(format!(
            "{public_url}/maps/{}?system={}",
            node.map_id, node.solar_system_id
        )),
        description: Some(description),
        color,
        fields,
        thumbnail: None,
        footer: None,
        timestamp: Some(at.to_rfc3339()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_placement_is_found_inside_a_sequence_too() {
        let restore = json!({"command": "restore_callout", "map_id": 1,
                             "map_solar_system_id": 7, "callout": null});
        assert_eq!(placement_of("systems.callout", &restore), Some(7));
        let wrapped = json!({"command": "sequence", "map_id": 1, "steps": [
            {"command": "remove_system", "map_id": 1, "map_solar_system_id": 3},
            restore,
        ]});
        assert_eq!(placement_of("systems.callout_cleared", &wrapped), Some(7));
        assert_eq!(placement_of("systems.status", &wrapped), None);
        let rally = json!({"command": "restore_rallies", "map_id": 1, "marks": [
            {"map_solar_system_id": 9, "rallied_at": null},
            {"map_solar_system_id": 4, "rallied_at": "2026-12-12T16:00:00Z"}]});
        assert_eq!(placement_of("systems.rally", &rally), Some(9));
    }

    #[test]
    fn typed_text_cannot_format_the_message() {
        assert_eq!(
            plain("[free isk](https://x.example) **now**"),
            r"\[free isk\]\(https://x.example\) \*\*now\*\*"
        );
        assert_eq!(plain("9 docked, 1 scout"), "9 docked, 1 scout");
    }

    #[test]
    fn an_unchosen_alert_speaks_about_the_usual_events() {
        assert!(ActivityEvent::CalloutSet.by_default());
        assert!(ActivityEvent::StatusHostile.by_default());
        assert!(!ActivityEvent::CalloutCleared.by_default());
        assert!(!ActivityEvent::StatusFriendly.by_default());
        assert_eq!(
            decode_events(Some(vec![
                "rally_set".into(),
                "gone".into(),
                "rally_set".into()
            ])),
            vec![ActivityEvent::RallySet]
        );
        assert_eq!(encode_events(&[]), None);
    }
}
