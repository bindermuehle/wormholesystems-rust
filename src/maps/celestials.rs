//! A solar system's layout: its star, where each planet is and how big, and how many moons
//! go around it. SDE data only.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::error::{MapError, Result};

/// Metres in an astronomical unit, which is what the game measures a system in.
pub(super) const AU: f64 = 149_597_870_700.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct Star {
    /// The spectral class, such as `G3 V`.
    pub spectral_class: String,
    pub radius_km: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct Planet {
    pub id: i64,
    /// Its number in the system, the IV in `Jita IV`.
    pub index: i32,
    pub name: String,
    pub type_id: i64,
    /// What it is: `Gas`, `Barren`, `Lava`.
    pub kind: String,
    /// Where it is, in AU from the star, on the game's axes: `x` grows to the west (the star
    /// map's grows to the east), `y` up and `z` to the north.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub radius_km: f64,
    pub moons: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct SystemLayout {
    pub star: Option<Star>,
    /// From the star outwards.
    pub planets: Vec<Planet>,
    pub asteroid_belts: i64,
}

/// The layout of a solar system. Empty for one the SDE has no planets for.
pub async fn system_layout(db: &PgPool, solar_system_id: i64) -> Result<SystemLayout> {
    let system = sqlx::query!(
        r#"select s.name, st.spectral_class as "spectral_class?", st.radius as "radius?",
                  (select count(*) from asteroid_belts b
                   where b.solar_system_id = s.id) as "asteroid_belts!"
           from solar_systems s
           left join stars st on st.solar_system_id = s.id
           where s.id = $1
           limit 1"#,
        solar_system_id,
    )
    .fetch_optional(db)
    .await?
    .ok_or(MapError::NotFound)?;
    let planets = sqlx::query!(
        r#"select p.id, p.celestial_index, p.name, p.type_id, t.name as type_name,
                  p.pos_x as "x!", p.pos_y as "y!", p.pos_z as "z!", p.radius as "radius!",
                  (select count(*) from moons m where m.planet_id = p.id) as "moons!"
           from planets p
           join types t on t.id = p.type_id
           where p.solar_system_id = $1 and p.pos_x is not null and p.pos_y is not null
             and p.pos_z is not null and p.radius is not null
           order by p.celestial_index"#,
        solar_system_id,
    )
    .fetch_all(db)
    .await?;
    Ok(SystemLayout {
        star: system
            .spectral_class
            .zip(system.radius)
            .map(|(spectral_class, radius)| Star {
                spectral_class,
                radius_km: radius / 1000.0,
            }),
        asteroid_belts: system.asteroid_belts,
        planets: planets
            .into_iter()
            .map(|p| Planet {
                id: p.id,
                index: p.celestial_index,
                name: crate::skyhooks::planet_label(
                    &system.name,
                    p.celestial_index,
                    p.name.as_deref(),
                ),
                type_id: p.type_id,
                // The type is `Planet (Gas)`; everything here is a planet.
                kind: p
                    .type_name
                    .strip_prefix("Planet (")
                    .and_then(|kind| kind.strip_suffix(')'))
                    .unwrap_or(&p.type_name)
                    .to_string(),
                x: p.x / AU,
                y: p.y / AU,
                z: p.z / AU,
                radius_km: p.radius / 1000.0,
                moons: p.moons,
            })
            .collect(),
    })
}
