// Where the intel dialog is: which section, what it is filtered to and what is picked. Kept
// on the map rather than in the dialog, so closing it to look at the chain and opening it
// again continues the search, and one section can open another.

import type { IntelKind } from '$lib/api/types/IntelKind';
import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
import type { StructureLink } from '$lib/map/structure-intel';
import { isWormholeClass } from '$lib/map/classes';
import { emptyFilter, type SystemFilter, type TypeFilter } from '$lib/map/wormhole-space';

export type IntelSection = 'systems' | 'intel' | 'structures' | 'wormholes';

export const SECTION_LABELS: Record<IntelSection, string> = {
	systems: 'Wormhole systems',
	intel: 'Our intel',
	structures: 'Structures',
	wormholes: 'Wormhole types',
};

/**
 * `map` is what this map knows; `mine` is where the viewer's own items are, which only they
 * see; `public` is what EVE tells everybody.
 */
export type StructureFilter = {
	term: string;
	view: 'map' | 'mine' | 'public';
	/** Of the public ones, only those in a system the tab draws. */
	nearby?: boolean;
};

/**
 * The structure picked: one written down, one on the map's list because a member shares all
 * of theirs (by EVE's id), one a corporation shares with the map, one the
 * viewer has items in, a public one, or the one about to be written down.
 */
export type StructurePick =
	| { kind: 'known' | 'shared' | 'corporation' | 'mine' | 'public'; id: number }
	/** `instead`: the link was pasted on another structure that could have used one. */
	| { kind: 'new'; link?: StructureLink; instead?: boolean; systemId?: number };

export type NotedFilter = { term: string; kind: IntelKind | 'all' };

/** Everything a link replaces, for going back to it. */
type Place = {
	section: IntelSection;
	systems: SystemFilter;
	notes: NotedFilter;
	structures: StructureFilter;
	types: TypeFilter;
	system: SystemSearchResult | null;
	noted: SystemSearchResult | null;
	structure: StructurePick | null;
	code: string | null;
	/** How far the list was scrolled. */
	top: number;
};

const emptyNotes = (): NotedFilter => ({ term: '', kind: 'all' });
const emptyStructures = (): StructureFilter => ({ term: '', view: 'map' });
const emptyTypes = (): TypeFilter => ({ term: '', from: null, to: null, size: null });

export class IntelBrowser {
	open = $state(false);
	section = $state<IntelSection>('systems');
	systems = $state<SystemFilter>(emptyFilter());
	notes = $state<NotedFilter>(emptyNotes());
	structures = $state<StructureFilter>(emptyStructures());
	types = $state<TypeFilter>(emptyTypes());
	/** The system each list has picked; what it says about it is the list's neighbour. */
	system = $state.raw<SystemSearchResult | null>(null);
	noted = $state.raw<SystemSearchResult | null>(null);
	structure = $state.raw<StructurePick | null>(null);
	/** A link pasted for a structure the map has, for its panel to open the form with. */
	relink = $state.raw<StructureLink | null>(null);
	/** A link pasted on the map, for the structures section to take once it is open. */
	pasted = $state.raw<StructureLink | null>(null);
	/** The wormhole type picked, by code. */
	code = $state<string | null>(null);
	/** Notes, a callout or a structure are being written, so Escape and a click outside leave it open. */
	editing = $state(false);

	/** The element the section's list scrolls in. */
	scroller: HTMLElement | null = null;
	#restoreTop = 0;

	/** The places links were followed from, the latest last. */
	#trail = $state.raw<Place[]>([]);
	/** The section `back` leads to, if a link was followed to get here. */
	readonly cameFrom = $derived(this.#trail.at(-1)?.section ?? null);

	/** A section by itself, from its beginning. Following a link is the other way in. */
	start(section: IntelSection) {
		this.#trail = [];
		if (section === 'systems') {
			this.systems = emptyFilter();
			this.system = null;
		} else if (section === 'intel') {
			this.notes = emptyNotes();
			this.noted = null;
		} else if (section === 'structures') {
			this.structures = emptyStructures();
			this.structure = null;
		} else {
			this.types = emptyTypes();
			this.code = null;
		}
		this.section = section;
	}

	/** Every system that has this hole as a static. */
	showSystemsWith(code: string) {
		this.#leave();
		this.systems = { ...emptyFilter(), statics: [code] };
		this.system = null;
		this.section = 'systems';
	}

	/** One system in the wormhole systems. */
	showSystem(system: SystemSearchResult) {
		this.#leave();
		this.systems = { ...emptyFilter(), term: system.name };
		this.system = system;
		this.section = 'systems';
	}

	/** Where a system is read about: only wormhole systems are in the first section. */
	sectionFor(system: SystemSearchResult): IntelSection {
		return isWormholeClass(system.wormhole_class_id) ? 'systems' : 'intel';
	}

	/** Open the dialog on a system, or go there when it is open already. */
	openOn(system: SystemSearchResult) {
		const wasOpen = this.open;
		if (this.sectionFor(system) === 'systems') this.showSystem(system);
		else {
			this.#leave();
			this.notes = { ...emptyNotes(), term: system.name };
			this.noted = system;
			this.section = 'intel';
		}
		// From the map there is nowhere in the dialog to go back to.
		if (!wasOpen) this.#trail = [];
		this.open = true;
	}

	/** Open the dialog on a structure, from a list outside of it. */
	openStructure(pick: StructurePick, filter: Partial<StructureFilter> = {}) {
		this.#trail = [];
		this.structures = { ...emptyStructures(), ...filter };
		this.structure = pick;
		this.section = 'structures';
		this.open = true;
	}

	/** One structure, from a system it is in. */
	showStructure(pick: StructurePick, filter: Partial<StructureFilter> = {}) {
		this.#leave();
		this.structures = { ...emptyStructures(), ...filter };
		this.structure = pick;
		this.section = 'structures';
	}

	/** Open the dialog on the structure a link is to, new or known. */
	openLink(link: StructureLink) {
		this.start('structures');
		this.pasted = link;
		this.open = true;
	}

	showType(code: string) {
		this.#leave();
		this.types = emptyTypes();
		this.code = code;
		this.section = 'wormholes';
	}

	/** To where the last link was followed, as it was then. */
	back() {
		const place = this.#trail.at(-1);
		if (!place) return;
		this.#trail = this.#trail.slice(0, -1);
		const { top, ...rest } = place;
		Object.assign(this, rest);
		this.#restoreTop = top;
	}

	/** Where a list that just appeared starts. Says it once: after that it is the top. */
	takeTop(): number {
		const top = this.#restoreTop;
		this.#restoreTop = 0;
		return top;
	}

	#leave() {
		const place: Place = {
			section: this.section,
			systems: $state.snapshot(this.systems),
			notes: $state.snapshot(this.notes),
			structures: $state.snapshot(this.structures),
			types: $state.snapshot(this.types),
			system: this.system,
			noted: this.noted,
			structure: this.structure,
			code: this.code,
			top: this.scroller?.scrollTop ?? 0,
		};
		this.#trail = [...this.#trail, place];
	}
}
