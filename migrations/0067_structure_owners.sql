-- The owner of a structure is a corporation, or an alliance when that is all a member knows,
-- rather than whatever somebody typed.
alter table map_structures
    drop column owner,
    add column owner_corporation_id bigint references corporations (id),
    add column owner_alliance_id bigint references alliances (id),
    add constraint map_structures_one_owner
        check (owner_corporation_id is null or owner_alliance_id is null);
