-- Who wrote a system's notes and who changed them last, and when. The notes are one text
-- anyone with write access edits, so the first author stays through every later edit and
-- only clearing the notes starts over.
--
-- Notes written before this have neither: nothing is made up for them, and the next edit
-- names its editor.

alter table map_systems
    add column notes_created_at timestamptz,
    add column notes_created_by bigint references characters (id) on delete set null,
    add column notes_updated_at timestamptz,
    add column notes_updated_by bigint references characters (id) on delete set null,
    -- Nothing is left behind once the notes are gone.
    add constraint map_systems_notes_whole check (
        coalesce(notes, '') <> ''
        or (notes_created_at is null and notes_created_by is null
            and notes_updated_at is null and notes_updated_by is null)
    );
