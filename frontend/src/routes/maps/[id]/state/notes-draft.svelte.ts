// Editing a system's notes: the draft, what it was started from, and what to do when someone
// else saved in between. The notes card and the intel dialog are both a face on this.

import type { NotesSave } from './systems';

export interface NotesHost {
	/** The notes as last read from the server. */
	stored(): string | null;
	save(notes: string | null, expected: string | null): Promise<NotesSave>;
}

export class NotesDraft {
	editing = $state(false);
	text = $state('');
	/** Someone else saved while this was open: theirs is stored, ours still in `text`. */
	conflict = $state(false);
	// The notes as they were when the editor opened. The save sends them along, and the
	// server refuses it when someone else has saved since.
	private base: string | null = null;
	// Counts the times it was put away, so a save that comes back later knows it was.
	private round = 0;

	constructor(private host: NotesHost) {}

	/** Open on what is stored; with a conflict standing, that drops the draft for theirs. */
	start() {
		this.text = this.host.stored() ?? '';
		this.base = this.host.stored();
		this.conflict = false;
		this.editing = true;
	}

	close() {
		this.round += 1;
		this.editing = false;
		this.conflict = false;
	}

	async save() {
		const { base } = this;
		this.close();
		const round = this.round;
		const outcome = await this.host.save(this.text.trim() || null, base);
		// Their notes are coming back from the server; the draft is still here, so the editor
		// reopens on it with the choice. Unless it has moved on meanwhile.
		if (outcome === 'conflict' && this.round === round && !this.editing) {
			this.editing = true;
			this.conflict = true;
		}
	}

	/** Save the draft over theirs, now that it is known what gets replaced. */
	overwrite() {
		this.base = this.host.stored();
		void this.save();
	}
}
