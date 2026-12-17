-- Structures a map has written down, whoever owns them, and the pilots' own items that
-- show one is still there.

create table map_structures (
    id              bigint generated always as identity primary key,
    -- The map, never a tab of it.
    map_id          bigint not null references maps (id) on delete cascade,
    -- EVE's id, for one that came from somebody's items. What ESI says about it is in
    -- `structures`; the columns below are what members wrote, and win where they are set.
    structure_id    bigint,
    solar_system_id bigint references solar_systems (id),
    type_id         bigint references types (id),
    name            text,
    owner           text,
    notes           text,
    -- Marked as gone by a member.
    gone_at         timestamptz,
    created_at      timestamptz not null default now(),
    created_by      bigint references characters (id) on delete set null,
    updated_at      timestamptz not null default now(),
    updated_by      bigint references characters (id) on delete set null,

    unique (map_id, structure_id)
);

-- Where a character has items in a player structure, from its asset list. Private to the
-- character's user until they share the structure with a map.
create table asset_structures (
    character_id  bigint not null references characters (id) on delete cascade,
    structure_id  bigint not null,
    -- A few of the items there, to tell taking them out from losing them. Never what
    -- they are.
    item_ids      bigint[] not null,
    first_seen_at timestamptz not null default now(),
    last_seen_at  timestamptz not null default now(),
    -- When nothing was there any more, and what became of the items:
    -- `moved` | `asset_safety` | `vanished`.
    missing_at    timestamptz,
    missing       text,

    primary key (character_id, structure_id),
    check ((missing_at is null) = (missing is null))
);

-- When each character's asset list was last read.
create table asset_reads (
    character_id bigint primary key references characters (id) on delete cascade,
    read_at      timestamptz not null default now()
);

-- The structures a pilot lets a map know they have items in. Kept apart from
-- `map_structures` and out of its history: nobody's undo shares what its pilot took back.
create table map_structure_seeds (
    map_id       bigint not null references maps (id) on delete cascade,
    structure_id bigint not null,
    character_id bigint not null references characters (id) on delete cascade,
    created_at   timestamptz not null default now(),

    primary key (map_id, structure_id, character_id)
);

create index map_structure_seeds_character on map_structure_seeds (character_id, structure_id);
