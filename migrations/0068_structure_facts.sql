-- What ESI says about a structure depends on who asks, so what one pilot was told is not for
-- others to see. It is kept where it was learned: with the pilot who has items there, and
-- with each map a member told. `structures` is for the whole instance and plays no part.

alter table asset_structures
    add column name                 text,
    add column solar_system_id      bigint references solar_systems (id),
    add column type_id              bigint references types (id),
    add column owner_corporation_id bigint references corporations (id),
    -- When ESI last described it to this character. Null when it never did.
    add column described_at         timestamptz;

-- Apart from `map_structures` and out of its history: an undo does not unlearn anything.
create table map_structure_facts (
    map_id               bigint not null references maps (id) on delete cascade,
    structure_id         bigint not null,
    name                 text not null,
    solar_system_id      bigint references solar_systems (id),
    type_id              bigint references types (id),
    owner_corporation_id bigint references corporations (id),
    described_at         timestamptz not null,

    primary key (map_id, structure_id)
);

alter table map_structures drop column vouched;
