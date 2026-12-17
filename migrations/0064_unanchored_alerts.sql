-- The alerts page stores the ticked events also when nobody changed them. The ones still
-- on what used to be the usual set get the new event with it; a set somebody chose stays.
update map_alerts
set structure_events = structure_events || 'unanchored'::text
where kind = 'structure_attack'
  and structure_events @> array['under_attack', 'lost_shields', 'lost_armor', 'reinforced',
                                'destroyed', 'unanchoring']
  and structure_events <@ array['under_attack', 'lost_shields', 'lost_armor', 'reinforced',
                                'destroyed', 'unanchoring'];
