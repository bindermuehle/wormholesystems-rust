-- The size a hole of this jump mass admits, in the game's four bands.
--
-- 0019 drew the lines at 300,000,000 and 1,000,000,000 kg, inclusive. That put the
-- 1,000,000,000 kg holes (D792, B449 and ten more), which the game calls Extra large and
-- which freighters and capitals use, at Large; and battleship holes of 300,000,000 kg at
-- Medium. The website and the desktop app already drew them at 62,000,000 and 375,000,000,
-- so a connection's locked size and the size its type was shown with disagreed.
--
-- Now the same everywhere: Small up to 5,000,000 kg, Medium up to 62,000,000, Large below
-- 1,000,000,000 (battleships, the Orca, C729's 410,000,000), Extra large from 1,000,000,000.

create or replace function map_size_for_jump_mass(kg bigint)
returns wormhole_size language sql immutable as $$
    select case
        when kg is null then null
        when kg <= 5000000 then 'small'::wormhole_size
        when kg <= 62000000 then 'medium'::wormhole_size
        when kg < 1000000000 then 'large'::wormhole_size
        else 'xl'::wormhole_size
    end;
$$;

-- Holes already identified take the size the corrected bands give them. The update
-- trigger applies the locked size itself; this only names the rows it has to touch.
update wormholes w
set size = locked.size
from (select id, wormhole_locked_size(id) as size from wormholes) locked
where locked.id = w.id
  and locked.size is not null
  and w.size is distinct from locked.size;
