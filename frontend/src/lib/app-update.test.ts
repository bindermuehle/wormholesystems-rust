import { describe, expect, it } from 'vitest';

import { versionWatch } from './app-update';

describe('versionWatch', () => {
	it('tells of another version once, and again when that changes', () => {
		const watch = versionWatch('a');
		let told = 0;
		watch.onChange(() => told++);
		watch.note('a');
		watch.note(null);
		expect(told).toBe(0);
		watch.note('b');
		watch.note('b');
		expect(told).toBe(1);
		watch.note('c');
		expect(told).toBe(2);
	});

	it('keeps what it heard before anybody listened', () => {
		const watch = versionWatch('a');
		watch.note('b');
		let told = 0;
		watch.onChange(() => told++);
		expect(told).toBe(1);
	});

	it('says nothing when the tab does not know its own', () => {
		const watch = versionWatch('');
		let told = 0;
		watch.onChange(() => told++);
		watch.note('b');
		expect(told).toBe(0);
	});
});
