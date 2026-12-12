// The alert vocabulary, shared between the alerts page (labelling saved alerts) and the
// alert form (offering the choices). One table per concept, so the two surfaces cannot
// drift apart.

import type { ActivityEvent } from '$lib/api/types/ActivityEvent';
import type { AlertDelivery } from '$lib/api/types/AlertDelivery';
import type { AlertKind } from '$lib/api/types/AlertKind';
import type { AlertMention } from '$lib/api/types/AlertMention';
import type { DisabledReason } from '$lib/api/types/DisabledReason';
import type { JumpShip } from '$lib/api/types/JumpShip';
import type { MapAlert } from '$lib/api/types/MapAlert';
import type { Side } from '$lib/api/types/Side';
import type { Subject } from '$lib/api/types/Subject';
import { defaultEvents, eventsOf } from '$lib/map/structures';

export const ALERT_KINDS: { value: AlertKind; label: string; blurb: string }[] = [
	{
		value: 'killmail',
		label: 'Kills near the chain',
		blurb: 'Every kill within reach, optionally narrowed to who is involved.',
	},
	{
		value: 'proximity',
		label: 'System near the chain',
		blurb: 'Fires when the chain comes within gate range of a system you name.',
	},
	{
		value: 'jump_range',
		label: 'Capital jump range',
		blurb:
			'Fires when a k-space exit lands within a capital jump of a system you name. ' +
			'Measured in light years for the hull you pick, not in gates.',
	},
	{
		value: 'structure_attack',
		label: 'Structure attacks and changes',
		blurb:
			'Fires when something is done to a structure, tower, customs office or skyhook that a ' +
			'member shares with this map. You pick which events. Members share theirs from the ' +
			'Structures card on the map.',
	},
	{
		value: 'structure_fuel',
		label: 'Structure fuel',
		blurb:
			'Fires a set number of days before a shared structure runs out of fuel, and on the ' +
			"fuel events you pick, such as EVE's own warning for a tower or a Metenox.",
	},
	{
		value: 'activity',
		label: 'Map activity',
		blurb:
			'Fires when a member does something on the map that others should hear about: a ' +
			'callout set or cleared, a rally point set, a system marked hostile. You pick which. ' +
			'Two alerts can treat them differently, one pinging a role for a new callout and ' +
			'another only saying when it is gone.',
	},
];

/**
 * What an activity alert can speak about, in the order the form lists them. `usual` marks
 * what an alert that never chose speaks about, the same set the server falls back to.
 */
export const ACTIVITY_EVENTS: { value: ActivityEvent; label: string; usual: boolean }[] = [
	{ value: 'callout_set', label: 'A callout is set', usual: true },
	{ value: 'callout_cleared', label: 'A callout is cleared', usual: false },
	{ value: 'rally_set', label: 'A rally point is set', usual: true },
	{ value: 'status_hostile', label: 'A system is marked hostile', usual: true },
	{ value: 'status_active', label: 'A system is marked active', usual: false },
	{ value: 'status_friendly', label: 'A system is marked friendly', usual: false },
	{ value: 'status_unscanned', label: 'A system is marked unscanned', usual: false },
	{ value: 'status_empty', label: 'A system is marked empty', usual: false },
	{ value: 'status_unknown', label: "A system's status is cleared", usual: false },
];

export const USUAL_ACTIVITY_EVENTS: ActivityEvent[] = ACTIVITY_EVENTS.filter((e) => e.usual).map(
	(e) => e.value,
);

/** The kinds that are about the members' structures rather than the chain. */
export function isStructureKind(kind: AlertKind): boolean {
	return kind === 'structure_attack' || kind === 'structure_fuel';
}

export function kindLabel(kind: AlertKind): string {
	return ALERT_KINDS.find((k) => k.value === kind)?.label ?? kind;
}

/** `base` is the hull's jump range in light years at JDC 0, mirroring the server. */
export const JUMP_SHIPS: { value: JumpShip; label: string; base: number }[] = [
	{ value: 'dreadnought', label: 'Dreadnought', base: 3.5 },
	{ value: 'carrier', label: 'Carrier', base: 3.5 },
	{ value: 'force_auxiliary', label: 'Force Auxiliary', base: 3.5 },
	{ value: 'supercarrier', label: 'Supercarrier', base: 3.0 },
	{ value: 'titan', label: 'Titan', base: 3.0 },
	{ value: 'jump_freighter', label: 'Jump Freighter', base: 5.0 },
	{ value: 'rorqual', label: 'Rorqual', base: 5.0 },
	{ value: 'black_ops', label: 'Black Ops', base: 4.0 },
];

export function shipLabel(ship: string | null): string | null {
	return JUMP_SHIPS.find((s) => s.value === ship)?.label ?? null;
}

/** The same arithmetic the server does: "JDC 5" means nothing until it is light years. */
export function jumpRangeLy(ship: JumpShip, jdcLevel: number): string {
	const base = JUMP_SHIPS.find((s) => s.value === ship)?.base ?? 3.5;
	return (base * (1 + 0.2 * jdcLevel)).toFixed(1);
}

export const DELIVERY_LABEL = {
	webhook: 'Channel webhook',
	discord_dm: 'Direct message',
	discord_channel: 'Bot channel',
} satisfies Record<AlertDelivery, string>;

/**
 * `label` is the picker's imperative copy, `summary` the saved row's descriptive copy.
 * `creator` is never offered by the form (it filters it out), but a saved alert can
 * carry it, so the row copy knows it.
 */
export const ALERT_MENTIONS: { value: AlertMention; label: string; summary: string }[] = [
	{ value: 'none', label: 'No ping', summary: 'No ping' },
	{ value: 'creator', label: 'Ping the creator', summary: 'Pings the creator' },
	{ value: 'role', label: 'Ping a role', summary: 'Pings a role' },
	{ value: 'everyone', label: 'Ping everyone', summary: 'Pings everyone' },
];

export function mentionSummary(mention: AlertMention): string {
	return ALERT_MENTIONS.find((m) => m.value === mention)?.summary ?? mention;
}

export const RULE_SUBJECTS: { value: Subject; label: string }[] = [
	{ value: 'alliance', label: 'Alliance' },
	{ value: 'corporation', label: 'Corporation' },
	{ value: 'character', label: 'Character' },
	{ value: 'ship_type', label: 'Ship type' },
	{ value: 'ship_group', label: 'Ship group' },
];

export const RULE_SIDES: { value: Side; label: string }[] = [
	{ value: 'either', label: 'either side' },
	{ value: 'victim', label: 'the victim' },
	{ value: 'attacker', label: 'the killer' },
];

/** Why an alert was switched off, when it was not by hand. */
export const DISABLED_REASON = {
	manual: 'Turned off by hand',
	discord_unlinked: 'The creator unlinked their Discord account',
	access_revoked: 'The creator lost access to this map',
	destination_gone: 'Discord rejected the destination: the webhook or channel is gone',
	delivery_failed: 'Too many failed deliveries',
} satisfies Record<DisabledReason, string>;

/** One line saying what a saved alert watches for, for its row in the list. */
export function alertSummary(alert: MapAlert): string {
	const target = alert.target_system_name ?? 'a system';
	if (alert.kind === 'activity') {
		const chosen = alert.activity_events.length > 0 ? alert.activity_events : USUAL_ACTIVITY_EVENTS;
		const events = ACTIVITY_EVENTS.filter((e) => chosen.includes(e.value)).map((e) =>
			e.label.toLowerCase(),
		);
		return `On the map: ${events.join(', ')}`;
	}
	if (alert.kind === 'structure_attack' || alert.kind === 'structure_fuel') {
		const chosen =
			alert.structure_events.length > 0 ? alert.structure_events : defaultEvents(alert.kind);
		const events = eventsOf(alert.kind)
			.filter((e) => chosen.includes(e.kind))
			.map((e) => e.label.toLowerCase());
		if (alert.kind === 'structure_attack') return `Shared structures: ${events.join(', ')}`;
		const days = alert.fuel_days ?? 0;
		const ahead = `${days} ${days === 1 ? 'day' : 'days'} of fuel left`;
		return `Shared structures: ${[ahead, ...events].join(', ')}`;
	}
	if (alert.kind === 'jump_range') {
		const ship = shipLabel(alert.ship_type ?? null) ?? 'a capital';
		return `An exit within ${ship} range (JDC ${alert.jdc_level ?? 0}) of ${target}`;
	}
	const within = `within ${alert.max_jumps} ${alert.max_jumps === 1 ? 'jump' : 'jumps'}`;
	if (alert.kind === 'killmail') {
		const rules = alert.filters.length;
		return rules === 0
			? `Anything that dies ${within}`
			: `${rules} ${rules === 1 ? 'filter' : 'filters'} (${alert.filter_match}), ${within}`;
	}
	if (alert.origin_system_name) {
		return `${target} ${within} of ${alert.origin_system_name}, through the chain`;
	}
	return `${target} ${within}`;
}
