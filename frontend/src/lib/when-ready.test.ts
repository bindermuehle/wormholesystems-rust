import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { whenReady } from './when-ready';

const after = (ms: number, fail = false) =>
	new Promise<void>((resolve, reject) => setTimeout(fail ? reject : resolve, ms));

describe('whenReady', () => {
	beforeEach(() => void vi.useFakeTimers());
	afterEach(() => void vi.useRealTimers());

	it('waits for the last answer, and a failed one is an answer', async () => {
		const show = vi.fn();
		whenReady([after(20), after(60, true), after(40)], 500, show);
		await vi.advanceTimersByTimeAsync(59);
		expect(show).not.toHaveBeenCalled();
		await vi.advanceTimersByTimeAsync(1);
		expect(show).toHaveBeenCalledOnce();
	});

	it('stops waiting when one is slow, and does not show twice', async () => {
		const show = vi.fn();
		whenReady([after(20), after(900)], 500, show);
		await vi.advanceTimersByTimeAsync(499);
		expect(show).not.toHaveBeenCalled();
		await vi.advanceTimersByTimeAsync(1);
		expect(show).toHaveBeenCalledOnce();
		await vi.advanceTimersByTimeAsync(1000);
		expect(show).toHaveBeenCalledOnce();
	});

	it('shows nothing once something else was picked', async () => {
		const show = vi.fn();
		const stop = whenReady([after(20)], 500, show);
		stop();
		await vi.advanceTimersByTimeAsync(1000);
		expect(show).not.toHaveBeenCalled();
	});
});
