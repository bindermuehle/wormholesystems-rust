-- Alerts about what people do on the map: a callout set or cleared, a rally point set, a
-- system marked hostile. The journal already records each of those as it happens; this is
-- only the alert's choice of which ones it speaks about.
--
-- Null is the usual set, so the choice only has to be stored once made, as with
-- `structure_events`.
alter table map_alerts add column activity_events text[];
