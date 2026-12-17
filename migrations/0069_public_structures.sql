-- The structures on EVE's public list, which anybody may know of. Apart from `structures`,
-- which also has what single pilots were told about the private ones they docked in.
create table public_structures (
    id                   bigint primary key,
    -- The last pass whose list it was on. Older than the newest one here: it is off the list.
    listed_at            timestamptz not null default now(),
    name                 text,
    solar_system_id      bigint references solar_systems (id),
    type_id              bigint references types (id),
    owner_corporation_id bigint references corporations (id),
    -- When ESI last described it, and when it was last asked to.
    described_at         timestamptz,
    asked_at             timestamptz
);

create index public_structures_listed_at on public_structures (listed_at);
