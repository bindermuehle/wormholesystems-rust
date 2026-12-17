-- A standing yes to what `map_structure_seeds` says one structure at a time: the map knows of
-- every structure this user's characters have items in, for as long as it is on.
alter table map_user_settings
    add column asset_structures_shared boolean not null default false;

-- The characters it goes for: every one of a user who turned it on and still has a grant.
create view map_asset_sharers as
    select mus.map_id, mus.user_id, c.id as character_id
    from map_user_settings mus
    join map_user_roles r on r.map_id = mus.map_id and r.user_id = mus.user_id
    join characters c on c.user_id = mus.user_id
    where mus.asset_structures_shared;

-- Whose items a map goes by for which structure, shared one by one or all of them.
create view map_structure_watchers as
    select s.map_id, s.structure_id, s.character_id, c.user_id
    from map_structure_seeds s
    join characters c on c.id = s.character_id
    -- Someone who lost access stops telling the map anything.
    join map_user_roles r on r.map_id = s.map_id and r.user_id = c.user_id
    union
    select sh.map_id, a.structure_id, sh.character_id, sh.user_id
    from map_asset_sharers sh
    join asset_structures a on a.character_id = sh.character_id;
