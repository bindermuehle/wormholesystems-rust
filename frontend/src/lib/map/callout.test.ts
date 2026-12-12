import { describe, expect, it } from 'vitest';

import type { MapSystemView } from '$lib/api/types/MapSystemView';
import { standingCallout, timeLeft } from './callout';

const NOW = Date.parse('2026-12-12T16:00:00Z');
const at = (minutes: number) => new Date(NOW + minutes * 60_000).toISOString();

const node = (expires_at: string | null) =>
	({
		kind: 'system',
		callout: { text: 'POS trap', set_at: at(-10), set_by: 'Scout One', expires_at },
	}) as MapSystemView;

describe('standingCallout', () => {
	it('stands until it is cleared when it has no end', () => {
		expect(standingCallout(node(null), NOW)?.text).toBe('POS trap');
	});

	it('is gone the moment its time is up, without a refetch', () => {
		expect(standingCallout(node(at(1)), NOW)?.text).toBe('POS trap');
		expect(standingCallout(node(at(0)), NOW)).toBeNull();
		expect(standingCallout(node(at(-5)), NOW)).toBeNull();
	});

	it('is nothing on a ghost or a system without one', () => {
		expect(standingCallout({ kind: 'ghost' } as MapSystemView, NOW)).toBeNull();
		expect(standingCallout({ kind: 'system', callout: null } as MapSystemView, NOW)).toBeNull();
	});
});

describe('timeLeft', () => {
	it('names the two largest units', () => {
		expect(timeLeft(at(45), NOW)).toBe('45m');
		expect(timeLeft(at(60), NOW)).toBe('1h');
		expect(timeLeft(at(200), NOW)).toBe('3h 20m');
		expect(timeLeft(at(14.5 * 60), NOW)).toBe('14h 30m');
		expect(timeLeft(at(24 * 60), NOW)).toBe('1d');
		expect(timeLeft(at(52 * 60 + 10), NOW)).toBe('2d 4h');
	});

	it('never says nothing is left of one still standing', () => {
		expect(timeLeft(at(0.2), NOW)).toBe('1m');
	});
});
