-- A structure can be written down from the link EVE's chat makes of it, which names its id.
-- What ESI told others about that id is not for everyone who can type it, so it only shows
-- once a member has shown they know the structure: they have items in it, or ESI describes
-- it to them as well.
alter table map_structures add column vouched boolean not null default false;

-- Until now an id could only come from a pilot's own items.
update map_structures set vouched = true where structure_id is not null;
