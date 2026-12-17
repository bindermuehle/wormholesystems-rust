import { createQuery, type CreateQueryOptions, type QueryKey } from '@tanstack/svelte-query';

import { debounced } from '$lib/debounced.svelte';
import { searchQuery } from '$lib/search-query.svelte';

/** EVE searches for no fewer letters. */
const EVE_MIN = 3;

/**
 * Picking something EVE knows by name. What the app knows answers on every keystroke; EVE is
 * asked as well once the typing pauses, and what it adds comes in without another key. The
 * states in between are told by `EveSearchNote` and `empty`. Component init only.
 */
export function eveSearch<
	T,
	L extends { by_part: boolean },
	K extends QueryKey,
	M extends QueryKey,
>(opts: {
	term: () => string;
	open: () => boolean;
	known: (settled: string) => CreateQueryOptions<T[], Error, T[], K>;
	/** The same search once EVE has been asked, so it has everything `known` has. */
	lookup: (settled: string) => CreateQueryOptions<L, Error, L, M>;
	rows: (answer: L) => T[];
}) {
	const known = searchQuery({
		term: opts.term,
		query: opts.known,
		enabled: opts.open,
		debounceMs: 40,
	});
	const term = $derived(opts.term().trim());
	const settled = debounced(() => opts.term().trim(), 300);
	const eve = createQuery(() => ({
		...opts.lookup(settled.current),
		enabled: opts.open() && settled.current.length >= EVE_MIN,
	}));
	/** EVE's answer, unless the typing has gone on since. */
	const answer = $derived(
		opts.open() && settled.current === term && term.length >= EVE_MIN ? eve.data : undefined,
	);
	const results = $derived(answer ? opts.rows(answer) : known.results);
	const asking = $derived(term.length >= EVE_MIN && !answer && !eve.isError);
	return {
		get results(): T[] {
			return results;
		},
		get asking() {
			return asking;
		},
		get failed() {
			return term.length >= EVE_MIN && eve.isError;
		},
		/** EVE was only asked for the exact name: nobody let it search as them. */
		get exactOnly() {
			return answer?.by_part === false;
		},
		/** What to say in place of an empty list. */
		get empty() {
			if (!known.searching) return 'Type at least two characters.';
			if (asking) return 'Asking EVE…';
			if (term.length < EVE_MIN) return 'None we know of. Type one more character to ask EVE.';
			return 'Nothing found.';
		},
	};
}
