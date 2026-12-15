// Where the intel dialog is: which section, what it is filtered to and what is picked. Kept
// on the map rather than in the dialog, so closing it to look at the chain and opening it
// again continues the search, and one section can open another.

import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
import { emptyFilter, type SystemFilter, type TypeFilter } from '$lib/map/wormhole-space';

export type IntelSection = 'systems' | 'intel' | 'wormholes';

export class IntelBrowser {
	open = $state(false);
	section = $state<IntelSection>('systems');
	systems = $state<SystemFilter>(emptyFilter());
	types = $state<TypeFilter>({ term: '', from: null, to: null, size: null });
	/** The system each list has picked; what it says about it is the list's neighbour. */
	system = $state.raw<SystemSearchResult | null>(null);
	noted = $state.raw<SystemSearchResult | null>(null);
	/** The wormhole type picked, by code. */
	code = $state<string | null>(null);
	/** Notes or a callout are being written, so Escape and a click outside leave it open. */
	editing = $state(false);

	/** Every system that has this hole as a static. */
	showSystemsWith(code: string) {
		this.systems = { ...emptyFilter(), statics: [code] };
		this.system = null;
		this.section = 'systems';
	}

	/** One system in the wormhole systems. Our intel starts over when it is next opened. */
	showSystem(system: SystemSearchResult) {
		this.systems = { ...emptyFilter(), term: system.name };
		this.system = system;
		this.noted = null;
		this.section = 'systems';
	}

	showType(code: string) {
		this.types = { term: '', from: null, to: null, size: null };
		this.code = code;
		this.section = 'wormholes';
	}
}
