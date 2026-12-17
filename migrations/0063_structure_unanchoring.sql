-- When a structure finishes unanchoring, while it does.
alter table corporation_structures add column unanchors_at timestamptz;

-- When ESI stopped listing it. The row stays until retention, since the notification
-- saying why can arrive later and still wants the name.
alter table corporation_structures add column gone_at timestamptz;

-- What the structure was called, which outlives the list it was read from.
alter table structure_events add column structure_name text;

update structure_events e
set structure_name = n.name
from (select coalesce(cs.structure_id, s.id) as id, coalesce(cs.name, s.name) as name
      from corporation_structures cs
      full join structures s on s.id = cs.structure_id) n
where n.id = e.structure_id;
