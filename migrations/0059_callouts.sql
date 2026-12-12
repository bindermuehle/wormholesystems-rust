-- A callout: one short line on a system for everyone looking at the map, "9 docked, 1
-- scout" or "Astrahus reinforced". The notes are for what stays true; this is for what is
-- true right now, so it says who set it and when, and can lapse on its own.
--
-- It is the map's, like the rest of the intel: every tab shows it, and it is still there
-- when a system that left the map comes back.

alter table map_systems
    add column callout            text check (char_length(callout) between 1 and 100),
    add column callout_at         timestamptz,
    add column callout_by         bigint references characters (id) on delete set null,
    add column callout_expires_at timestamptz,
    -- The time comes and goes with the text, and nothing else is left behind without it.
    add constraint map_systems_callout_whole check (
        (callout is null) = (callout_at is null)
        and (callout is not null or (callout_by is null and callout_expires_at is null))
    );

-- The callouts that still stand. A lapsed one stays in its row until the next is written
-- over it, so the reads go through here and none of them has to remember the clock.
create view map_system_callouts as
    select d.map_id, d.solar_system_id, d.callout as text, d.callout_at as set_at,
           d.callout_by as set_by_id, ch.name as set_by, d.callout_expires_at as expires_at
    from map_systems d
    left join characters ch on ch.id = d.callout_by
    where d.callout is not null
      and (d.callout_expires_at is null or d.callout_expires_at > now());
