-- Where a system's planets are and how big, from the SDE, for drawing its layout. The
-- positions are metres from the star, with y pointing out of the plane. The columns are
-- filled by the reseed that the raised seed revision brings, so nothing here backfills.

alter table planets
    add column pos_x double precision,
    add column pos_y double precision,
    add column pos_z double precision,
    -- Metres, as are the others.
    add column radius double precision;

alter table moons
    add column planet_id bigint references planets (id),
    add column radius double precision;

create table stars (
    id              bigint primary key,
    solar_system_id bigint not null references solar_systems (id),
    type_id         bigint not null references types (id),
    radius          double precision not null,
    spectral_class  text not null
);

-- A layout is read by system.
create index planets_solar_system_id on planets (solar_system_id);
create index moons_planet_id on moons (planet_id);
create index asteroid_belts_solar_system_id on asteroid_belts (solar_system_id);
create index stars_solar_system_id on stars (solar_system_id);
