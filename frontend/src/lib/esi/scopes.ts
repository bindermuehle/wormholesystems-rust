// The ESI scopes the app can use, with every surface's copy in one place: `blurb` is the
// settings page's one-liner, `body` the introduction dialog's fuller pitch. The optional
// ones are never asked for at sign-in or in the introduction; they are granted on purpose,
// from the settings page.

import BellRingIcon from '@lucide/svelte/icons/bell-ring';
import BuildingIcon from '@lucide/svelte/icons/building-2';
import FuelIcon from '@lucide/svelte/icons/fuel';
import MapPinIcon from '@lucide/svelte/icons/map-pin';
import PackageIcon from '@lucide/svelte/icons/package';
import RouteIcon from '@lucide/svelte/icons/route';
import SearchIcon from '@lucide/svelte/icons/search';
import ShieldIcon from '@lucide/svelte/icons/shield';
import ZapIcon from '@lucide/svelte/icons/zap';
import type { Component } from 'svelte';

export const LOCATION_SCOPE = 'esi-location.read_location.v1';
export const STRUCTURES_SCOPE = 'esi-universe.read_structures.v1';
export const NOTIFICATIONS_SCOPE = 'esi-characters.read_notifications.v1';
export const CORPORATION_STRUCTURES_SCOPE = 'esi-corporations.read_structures.v1';

export const ASSETS_SCOPE = 'esi-assets.read_assets.v1';
export const SEARCH_SCOPE = 'esi-search.search_structures.v1';

export interface EsiScope {
	scope: string;
	name: string;
	blurb: string;
	body: string;
	icon: Component;
}

export const ESI_SCOPES: EsiScope[] = [
	{
		scope: LOCATION_SCOPE,
		name: 'Character location',
		blurb: 'Puts you on your system, and measures distances from where you are.',
		body:
			'Where you are. Puts you on your system for everyone on the map, and measures ' +
			'every distance from where you actually are.',
		icon: MapPinIcon,
	},
	{
		scope: 'esi-location.read_online.v1',
		name: 'Online status',
		blurb: 'Stops the map reporting you as somewhere you left hours ago.',
		body:
			'Whether you are logged in, so the map stops reporting you as somewhere you left ' +
			'hours ago.',
		icon: ZapIcon,
	},
	{
		scope: 'esi-location.read_ship_type.v1',
		name: 'Ship type',
		blurb: 'Shows what you are flying, not just that you are there.',
		body:
			'What you are flying. The difference between "someone is in the hole" and ' +
			'"a Loki is in the hole".',
		icon: ShieldIcon,
	},
	{
		scope: 'esi-ui.write_waypoint.v1',
		name: 'Set waypoints',
		blurb: 'Lets the map put a destination straight into your client.',
		body:
			'Lets the map put a destination straight into your client, instead of you retyping ' +
			'system names.',
		icon: RouteIcon,
	},
];

export const OPTIONAL_SCOPES: EsiScope[] = [
	{
		scope: STRUCTURES_SCOPE,
		name: 'Structure names',
		blurb: 'Names the structures you dock in, private ones included, for everyone on the map.',
		body:
			'Names the structures you dock in. Public ones are named anyway; a private one only ' +
			'EVE shows to pilots on its docking list, so the map names it once one of them ' +
			'with this permission docks there.',
		icon: BuildingIcon,
	},
	{
		scope: NOTIFICATIONS_SCOPE,
		name: 'Notifications',
		blurb: "Tells the maps you share structures with when one of your corporation's is attacked.",
		body:
			'Your in-game notifications. Only the ones about structures are kept: a structure, ' +
			'tower, customs office or skyhook under attack, reinforced, lost or low on fuel. ' +
			'Nothing is read until you share structures with a map, and then only for that map.',
		icon: BellRingIcon,
	},
	{
		scope: CORPORATION_STRUCTURES_SCOPE,
		name: 'Corporation structures',
		blurb: 'Shows the maps you share structures with how long their fuel lasts.',
		body:
			"Your corporation's structure list with its fuel timers, so a map can warn days " +
			'before one runs dry. EVE only answers for a character with the Station Manager role.',
		icon: FuelIcon,
	},
	{
		scope: ASSETS_SCOPE,
		name: 'Assets',
		blurb: 'Finds the structures you have items in, and notices when one is gone.',
		body:
			'Where you have items. Leave one in a structure, an enemy one too, and it shows the ' +
			'structure is still alive. Only which structures is kept, never what you own, and only ' +
			'you see the list until you share it with a map.',
		icon: PackageIcon,
	},
	{
		scope: SEARCH_SCOPE,
		name: 'Search',
		blurb: 'Finds any pilot, corporation or alliance by part of the name.',
		body:
			"Searches EVE as you when you give someone access to a map or pick a structure's owner, " +
			'so one nobody here has met yet turns up by part of the name. Without it you type the ' +
			'full name. EVE calls this permission searching for structures, but it is never used ' +
			'for those.',
		icon: SearchIcon,
	},
];

export function scopeMeta(scope: string): EsiScope | undefined {
	return [...ESI_SCOPES, ...OPTIONAL_SCOPES].find((s) => s.scope === scope);
}

/** Grant what reading one's items takes, and come back to the map. */
export function assetGrantUrl(mapId: number): string {
	const scopes = encodeURIComponent([ASSETS_SCOPE, STRUCTURES_SCOPE].join(','));
	return `/auth/login?scopes=${scopes}&return_to=${encodeURIComponent(`/maps/${mapId}`)}`;
}
