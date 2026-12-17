import { infiniteQueryOptions, queryOptions } from '@tanstack/svelte-query';
import { api } from './client';
import type { IntelQuery } from './types/IntelQuery';
import type { JumpLogQuery } from './types/JumpLogQuery';
import type { KillmailScope } from './types/KillmailScope';
import type { WormholeSystemQuery } from './types/WormholeSystemQuery';

/** How many rows one scroll to the end of a list reads. */
const PAGE = 50;

/** Where the next page of a list that says its total starts, if there is one. */
function nextOffset(last: { total: number }, pages: unknown[]): number | undefined {
	const read = pages.length * PAGE;
	return read < last.total ? read : undefined;
}

// Every read goes through one of these, so the key hierarchy stays coherent in one place.
// Convention: the map socket invalidates ['maps', mapId, ...] prefixes; no page invalidates
// another page's keys except via these prefixes. `key` holds the prefixes writes invalidate;
// `q` holds one queryOptions per api read, named after the api method.

export const key = {
	me: ['me'] as const,
	myCharacters: ['me', 'characters'] as const,
	myTokens: ['me', 'tokens'] as const,
	serverStatus: ['server-status'] as const,
	// The myMaps list; also the prefix over every per-map subtree, so invalidating it
	// refreshes the list and all open map data at once.
	maps: ['maps'] as const,
	map: (id: number) => ['maps', id] as const,
	mapView: (id: number) => ['maps', id, 'view'] as const,
	signatures: (id: number) => ['maps', id, 'signatures'] as const,
	mapCharacters: (id: number) => ['maps', id, 'characters'] as const,
	userSettings: (id: number) => ['maps', id, 'user-settings'] as const,
	access: (id: number) => ['maps', id, 'access'] as const,
	killmails: (id: number) => ['maps', id, 'killmails'] as const,
	structures: (id: number) => ['maps', id, 'structures'] as const,
	structureIntel: (id: number) => ['maps', id, 'structure-intel'] as const,
	history: (id: number) => ['maps', id, 'history'] as const,
	watchlist: (id: number) => ['maps', id, 'watchlist'] as const,
	personalWatchlist: (id: number) => ['maps', id, 'personal-watchlist'] as const,
	ignored: (id: number) => ['maps', id, 'ignored'] as const,
	transferCounts: (id: number) => ['maps', id, 'transfer-counts'] as const,
	stale: (id: number) => ['maps', id, 'stale-connections'] as const,
	// A placement's member-gated details (the notes); the prefix covers every placement.
	details: (id: number) => ['maps', id, 'details'] as const,
	systemDetails: (id: number, mss: number) => ['maps', id, 'details', mss] as const,
	// A system the tab does not draw, as the panels show it; the prefix covers every one.
	unplaced: (id: number) => ['maps', id, 'unplaced'] as const,
	// What a removal set aside around a system; the prefix covers every system.
	removed: (id: number) => ['maps', id, 'removed'] as const,
	// Alerts, their events, webhooks and roles share this prefix: the alerts page edits
	// them together, so one invalidation covers all four.
	alerting: (id: number) => ['maps', id, 'alerting'] as const,
	// What the map has written down about systems; every search of it sits under this.
	intel: (id: number) => ['maps', id, 'intel'] as const,
	connectionJumps: (id: number, connectionId: number) =>
		['maps', id, 'connection-jumps', connectionId] as const,
};

const FIVE_MINUTES = 5 * 60_000;

export const q = {
	myCharacters: () =>
		queryOptions({ queryKey: key.myCharacters, queryFn: ({ signal }) => api.myCharacters(signal) }),
	myScopes: () =>
		queryOptions({ queryKey: ['me', 'scopes'], queryFn: ({ signal }) => api.myScopes(signal) }),
	myDiscord: () =>
		queryOptions({ queryKey: ['me', 'discord'], queryFn: ({ signal }) => api.myDiscord(signal) }),
	myTokens: () =>
		queryOptions({ queryKey: key.myTokens, queryFn: ({ signal }) => api.myTokens(signal) }),

	instance: () =>
		queryOptions({
			queryKey: ['instance'],
			queryFn: ({ signal }) => api.instance(signal),
			staleTime: Infinity,
		}),
	gridConfig: () =>
		queryOptions({
			queryKey: ['grid-config'],
			queryFn: ({ signal }) => api.gridConfig(signal),
			staleTime: Infinity,
		}),
	serverStatus: () =>
		queryOptions({
			queryKey: key.serverStatus,
			queryFn: ({ signal }) => api.serverStatus(signal),
			refetchInterval: 60_000,
		}),
	// Background refetch stays on for both feeds: a hidden tab must keep the data the
	// jump tracker and the cards read, like the old setInterval did.
	skyhooks: () =>
		queryOptions({
			queryKey: ['skyhooks'],
			queryFn: ({ signal }) => api.skyhooks(signal),
			refetchInterval: FIVE_MINUTES,
			refetchIntervalInBackground: true,
			staleTime: FIVE_MINUTES,
		}),
	eveScout: () =>
		queryOptions({
			queryKey: ['evescout'],
			queryFn: ({ signal }) => api.eveScout(signal),
			refetchInterval: FIVE_MINUTES,
			refetchIntervalInBackground: true,
			staleTime: FIVE_MINUTES,
		}),

	myMaps: () => queryOptions({ queryKey: key.maps, queryFn: ({ signal }) => api.myMaps(signal) }),
	mapView: (id: number) =>
		queryOptions({ queryKey: key.mapView(id), queryFn: ({ signal }) => api.fetchMap(id, signal) }),
	listSignatures: (id: number) =>
		queryOptions({
			queryKey: key.signatures(id),
			queryFn: ({ signal }) => api.listSignatures(id, signal),
		}),
	mapCharacters: (id: number) =>
		queryOptions({
			queryKey: key.mapCharacters(id),
			queryFn: ({ signal }) => api.mapCharacters(id, signal),
		}),
	mapUserSettings: (id: number) =>
		queryOptions({
			queryKey: key.userSettings(id),
			queryFn: ({ signal }) => api.mapUserSettings(id, signal),
		}),
	listAccess: (id: number) =>
		queryOptions({ queryKey: key.access(id), queryFn: ({ signal }) => api.listAccess(id, signal) }),
	// The list is scoped by the viewer's filter and the map's systems, so both are part of
	// the key; a kill frame invalidates the killmails prefix every variant sits under.
	// `selected` matters only to the filter that follows the selection.
	mapKillmails: (id: number, filter: KillmailScope, selected: number | null, systems: string) =>
		queryOptions({
			queryKey: [...key.killmails(id), filter, selected, systems],
			queryFn: ({ signal }) => api.mapKillmails(id, selected, signal),
		}),
	mapStructures: (id: number) =>
		queryOptions({
			queryKey: key.structures(id),
			queryFn: ({ signal }) => api.mapStructures(id, signal),
		}),
	structureIntel: (id: number) =>
		queryOptions({
			queryKey: [...key.structureIntel(id), 'list'],
			queryFn: ({ signal }) => api.structureIntel(id, signal),
		}),
	myAssetStructures: (id: number) =>
		queryOptions({
			queryKey: [...key.structureIntel(id), 'mine'],
			queryFn: ({ signal }) => api.myAssetStructures(id, signal),
		}),
	/** All of them, or those in one system. */
	publicStructures: (id: number, systemId: number | null = null) =>
		queryOptions({
			queryKey: [...key.structureIntel(id), 'public', systemId],
			queryFn: ({ signal }) => api.publicStructures(id, systemId, signal),
		}),
	mapHistory: (id: number) =>
		queryOptions({
			queryKey: key.history(id),
			queryFn: ({ signal }) => api.mapHistory(id, signal),
		}),
	listWatchlist: (id: number) =>
		queryOptions({
			queryKey: key.watchlist(id),
			queryFn: ({ signal }) => api.listWatchlist(id, signal),
		}),
	listPersonalWatchlist: (id: number) =>
		queryOptions({
			queryKey: key.personalWatchlist(id),
			queryFn: ({ signal }) => api.listPersonalWatchlist(id, signal),
		}),
	listIgnored: (id: number) =>
		queryOptions({
			queryKey: key.ignored(id),
			queryFn: ({ signal }) => api.listIgnored(id, signal),
		}),
	listStaleConnections: (id: number) =>
		queryOptions({
			queryKey: key.stale(id),
			queryFn: ({ signal }) => api.listStaleConnections(id, signal),
		}),
	transferCounts: (id: number) =>
		queryOptions({
			queryKey: key.transferCounts(id),
			queryFn: ({ signal }) => api.transferCounts(id, signal),
		}),

	listAlerts: (id: number) =>
		queryOptions({
			queryKey: [...key.alerting(id), 'alerts'],
			queryFn: ({ signal }) => api.listAlerts(id, signal),
		}),
	alertEvents: (id: number) =>
		queryOptions({
			queryKey: [...key.alerting(id), 'events'],
			queryFn: ({ signal }) => api.alertEvents(id, signal),
		}),
	listWebhooks: (id: number) =>
		queryOptions({
			queryKey: [...key.alerting(id), 'webhooks'],
			queryFn: ({ signal }) => api.listWebhooks(id, signal),
		}),
	listAlertRoles: (id: number) =>
		queryOptions({
			queryKey: [...key.alerting(id), 'roles'],
			queryFn: ({ signal }) => api.listAlertRoles(id, signal),
		}),

	unplacedSystem: (id: number, solarSystemId: number) =>
		queryOptions({
			queryKey: [...key.unplaced(id), solarSystemId],
			queryFn: ({ signal }) => api.unplacedSystem(id, solarSystemId, signal),
		}),
	removedOffer: (id: number, solarSystemId: number) =>
		queryOptions({
			queryKey: [...key.removed(id), solarSystemId],
			queryFn: ({ signal }) => api.removedOffer(id, solarSystemId, signal),
		}),
	systemDetails: (id: number, mss: number) =>
		queryOptions({
			queryKey: key.systemDetails(id, mss),
			queryFn: ({ signal }) => api.systemDetails(id, mss, signal),
		}),
	// Asked again on every open: a strategy may read the whole map (which way home is), more
	// than any key here could name. Keyed on what the names are built from too, so a renamed
	// end or a newly linked signature asks again while the menu is open.
	connectionBookmarks: (id: number, connectionId: number, basis: string) =>
		queryOptions({
			queryKey: ['maps', id, 'connection-bookmarks', connectionId, basis],
			queryFn: ({ signal }) => api.connectionBookmarks(id, connectionId, signal),
			staleTime: 0,
		}),
	// A page shorter than asked for is the last one.
	listConnectionJumps: (
		id: number,
		connectionId: number,
		query: Omit<JumpLogQuery, 'limit' | 'offset'>,
	) =>
		infiniteQueryOptions({
			queryKey: [...key.connectionJumps(id, connectionId), query],
			queryFn: ({ signal, pageParam }) =>
				api.listConnectionJumps(
					id,
					connectionId,
					{ ...query, limit: PAGE, offset: pageParam },
					signal,
				),
			initialPageParam: 0,
			getNextPageParam: (last, pages) => (last.length < PAGE ? undefined : pages.length * PAGE),
		}),
	mapIntel: (id: number, query: Omit<IntelQuery, 'limit' | 'offset'>) =>
		infiniteQueryOptions({
			queryKey: [...key.intel(id), 'list', query],
			queryFn: ({ signal, pageParam }) =>
				api.mapIntel(id, { ...query, limit: PAGE, offset: pageParam }, signal),
			initialPageParam: 0,
			getNextPageParam: nextOffset,
		}),
	/** What the map has written down about these systems, a page of them at most. */
	systemsIntel: (id: number, solarSystemIds: number[]) =>
		queryOptions({
			queryKey: [...key.intel(id), 'systems', solarSystemIds],
			queryFn: async ({ signal }) =>
				(
					await api.mapIntel(
						id,
						{ solar_system_ids: solarSystemIds.join(','), limit: PAGE },
						signal,
					)
				).systems,
		}),
	wormholeSystems: (query: Omit<WormholeSystemQuery, 'limit' | 'offset'>) =>
		infiniteQueryOptions({
			// One that looks at a map's own words for its systems is stale once those change.
			queryKey:
				query.map_id === undefined
					? ['wormhole-systems', query]
					: [...key.intel(query.map_id), 'wormhole-systems', query],
			queryFn: ({ signal, pageParam }) =>
				api.wormholeSystems({ ...query, limit: PAGE, offset: pageParam }, signal),
			initialPageParam: 0,
			getNextPageParam: nextOffset,
			staleTime: FIVE_MINUTES,
		}),
	systemLayout: (solarSystemId: number) =>
		queryOptions({
			queryKey: ['system-layout', solarSystemId],
			queryFn: ({ signal }) => api.systemLayout(solarSystemId, signal),
			staleTime: Infinity,
		}),
	wormholeTypes: () =>
		queryOptions({
			queryKey: ['wormhole-types'],
			queryFn: ({ signal }) => api.wormholeTypes(signal),
			staleTime: Infinity,
		}),
	searchMap: (id: number, term: string) =>
		queryOptions({
			queryKey: ['maps', id, 'search', term],
			queryFn: ({ signal }) => api.searchMap(id, term, signal),
		}),

	searchSystems: (term: string) =>
		queryOptions({
			queryKey: ['search', 'systems', term],
			queryFn: ({ signal }) => api.searchSystems(term, signal),
		}),
	searchShips: (term: string) =>
		queryOptions({
			queryKey: ['search', 'ships', term],
			queryFn: ({ signal }) => api.searchShips(term, signal),
		}),
	searchOrganizations: (term: string) =>
		queryOptions({
			queryKey: ['search', 'organizations', term],
			queryFn: ({ signal }) => api.searchOrganizations(term, signal),
		}),
	/** The same after asking EVE, so slower. */
	lookupOrganizations: (term: string) =>
		queryOptions({
			queryKey: ['search', 'organizations-in-eve', term],
			queryFn: ({ signal }) => api.lookupOrganizations(term, signal),
		}),
	searchAccessSubjects: (term: string) =>
		queryOptions({
			queryKey: ['search', 'access-subjects', term],
			queryFn: ({ signal }) => api.searchAccessSubjects(term, signal),
		}),
	/** The same after asking EVE, so slower. */
	lookupAccessSubjects: (term: string) =>
		queryOptions({
			queryKey: ['search', 'access-subjects-in-eve', term],
			queryFn: ({ signal }) => api.lookupAccessSubjects(term, signal),
		}),

	effectModifiers: (name: string, wormholeClassId: number) =>
		queryOptions({
			queryKey: ['effects', name, wormholeClassId],
			queryFn: ({ signal }) => api.effectModifiers(name, wormholeClassId, signal),
			staleTime: Infinity,
		}),
	threatAnalysis: (solarSystemId: number) =>
		queryOptions({
			queryKey: ['threat', solarSystemId],
			queryFn: ({ signal }) => api.threatAnalysis(solarSystemId, signal),
		}),
	signatureCatalog: () =>
		queryOptions({
			queryKey: ['reference', 'signature-catalog'],
			queryFn: ({ signal }) => api.signatureCatalog(signal),
			staleTime: Infinity,
			gcTime: Infinity,
		}),
	routingGraph: () =>
		queryOptions({
			queryKey: ['reference', 'routing-graph'],
			queryFn: ({ signal }) => api.routingGraph(signal),
			staleTime: Infinity,
			gcTime: Infinity,
		}),
};
