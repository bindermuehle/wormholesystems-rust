import { expect, gotoApp, test } from './fixtures';
import { addSystem, createMap } from './arrange';
import { createIdentity, grantAccess } from './db';

// The intel dialog: wormhole systems by what they are, the map's own intel, and the
// wormhole types, each reachable from the others.

const J122515 = 31001882; // C5 wormhole, static H296
const JITA = 30000142;

test('finds a system by class and static, and follows its static to the type and back', async ({
	page,
	api,
}) => {
	const mapId = await createMap(api, 'E2E Intel');
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await expect(dialog).toBeVisible();

	const rows = dialog.getByTestId('intel-system');
	await expect(rows).toHaveCount(50);
	await rows.last().scrollIntoViewIfNeeded();
	await expect(rows).toHaveCount(100);

	await dialog.getByTestId('intel-class-C5').click();
	await dialog.getByTestId('intel-static-5').click();
	await dialog.getByTestId('intel-system-term').fill('J122515');
	await expect(rows).toHaveCount(1);
	await expect(dialog.getByTestId('intel-total')).toHaveText('1 system');
	await rows.first().click();

	const detail = dialog.getByTestId('intel-system-detail');
	await expect(detail).toContainText('J122515');
	await expect(detail.getByTestId('layout-summary')).toContainText('10 planets, 55 moons');
	const giant = detail.getByTestId('layout-planet').nth(6);
	await expect(giant).toContainText('Gas');
	await expect(giant).toContainText('263,040 km');
	// Pointing at one in the list names it in the picture.
	await giant.hover();
	await expect(detail.getByTestId('system-layout').locator('svg text')).toHaveText('VII');
	// The choice of distances is kept for the next system, and the next visit.
	await detail.getByTestId('layout-scale').click();
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	await dialog.getByTestId('intel-system-term').fill('J122515');
	const found = rows.filter({ hasText: 'J122515' });
	await expect(found.getByTestId('intel-system-planets')).toHaveText('10');
	await expect(found.getByTestId('intel-system-moons')).toHaveText('55');
	await expect(found.getByTestId('intel-system-diameter')).toHaveText('95');
	await found.click();
	await expect(detail.getByTestId('layout-scale')).toHaveAttribute('aria-pressed', 'true');
	await detail.getByTestId('intel-detail-static').filter({ hasText: 'H296' }).click();
	const type = dialog.getByTestId('intel-type-detail');
	await expect(type).toContainText('H296');

	// Back to the systems, now everything with that hole rather than the search before it.
	await type.getByTestId('intel-type-systems').click();
	await expect(dialog.getByTestId('intel-static-code')).toContainText('H296');
	await expect(rows).toHaveCount(50);

	await dialog.getByTestId('intel-system-term').fill('J122515');
	await rows.filter({ hasText: 'J122515' }).click();
	await detail.getByTestId('intel-add').click();
	await expect(detail.getByTestId('intel-show')).toHaveText(/Show on the map/);
	await detail.getByTestId('intel-show').click();
	await expect(dialog).toBeHidden();
	await expect(page.getByTestId('map-canvas')).toContainText('J122515');

	// The search is still there when it is opened again.
	await page.getByTestId('intel-trigger').click();
	await expect(dialog.getByTestId('intel-system-term')).toHaveValue('J122515');
});

test('searches after a class was filtered and scrolled through', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E IntelSearch');
	await gotoApp(page, `/maps/${mapId}`);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	const rows = dialog.getByTestId('intel-system');
	await dialog.getByTestId('intel-class-C2').click();
	await expect(rows.first()).toContainText('C2');
	for (const count of [100, 150]) {
		await rows.last().scrollIntoViewIfNeeded();
		await expect.poll(() => rows.count()).toBeGreaterThanOrEqual(count);
	}

	// Following a link and coming back leaves the list where it was scrolled to.
	const scrolled = () =>
		rows.first().evaluate((row) => {
			let node = row.parentElement;
			while (node && getComputedStyle(node).overflowY !== 'auto') node = node.parentElement;
			return node?.scrollTop ?? 0;
		});
	const row = rows.nth(90);
	await row.scrollIntoViewIfNeeded();
	await row.click();
	const top = await scrolled();
	expect(top).toBeGreaterThan(500);
	await dialog.getByTestId('intel-detail-static').first().click();
	await expect(dialog.getByTestId('intel-type-detail')).toBeVisible();
	await page.keyboard.press('Alt+ArrowLeft');
	await expect(row).toHaveAttribute('aria-pressed', 'true');
	expect(Math.abs((await scrolled()) - top)).toBeLessThan(40);

	// Fewer pages than were read before, then none, then all of them again.
	await dialog.getByTestId('intel-system-term').fill('J122524');
	await expect(rows).toHaveCount(1);
	await dialog.getByTestId('intel-system-term').fill('nowhere');
	await expect(rows).toHaveCount(0);
	await dialog.getByTestId('intel-reset').click();
	await expect(rows.first()).toContainText('C1');
});

test('filters and sorts the wormhole types', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E IntelTypes');
	await gotoApp(page, `/maps/${mapId}`);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-wormholes').click();

	const rows = dialog.getByTestId('intel-type');
	await expect(rows.first()).toContainText('A009');
	await dialog.getByTestId('intel-type-to').click();
	await page.getByRole('option', { name: 'C13' }).click();
	await expect(rows).toHaveCount(1);
	await dialog.getByTestId('intel-type-to').click();
	await page.getByRole('option', { name: 'Anything' }).click();
	await dialog.getByTestId('intel-type-term').fill('h296');
	await expect(rows).toHaveCount(1);
});

test('lists what the map has written down, also after the system is gone', async ({
	page,
	api,
	browser,
}) => {
	const mapId = await createMap(api, 'E2E IntelNotes');
	const a = await addSystem(api, mapId, J122515);
	const b = await addSystem(api, mapId, JITA, { x: 560 });
	const post = async (path: string, data: Record<string, unknown>) =>
		expect(
			(
				await api.post(`/api/maps/${mapId}/systems/${path}`, { data: { map_id: mapId, ...data } })
			).ok(),
		).toBe(true);
	await post('set-notes', { map_solar_system_id: a, notes: 'Farms **sites** on Sundays' });
	await post('set-occupier', { map_solar_system_id: b, occupier: 'Perimeter Watch' });
	await post('remove-one', { map_solar_system_id: a });

	await gotoApp(page, `/maps/${mapId}`);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-intel').click();
	const rows = dialog.getByTestId('intel-noted-system');
	await expect(rows).toHaveCount(2);

	await dialog.getByTestId('intel-term').fill('sunday');
	await expect(rows).toHaveCount(1);
	await rows.first().click();
	await expect(dialog.getByTestId('intel-notes').locator('strong')).toHaveText('sites');
	await dialog.getByTestId('intel-term').fill('');
	await dialog.getByTestId('intel-kind').getByText('Occupier').click();
	await expect(rows).toHaveCount(1);
	await expect(rows.first()).toContainText('Perimeter Watch');

	// Only a wormhole system has a page to go to.
	await expect(rows.first().getByTestId('intel-noted-name')).toHaveCount(0);

	// A name opens the system in the catalogue, from the row and from what is said about it.
	const section = dialog.getByTestId('intel-section-intel');
	await dialog.getByTestId('intel-kind').getByText('Everything').click();
	await rows.filter({ hasText: 'J122515' }).click();
	await dialog.getByTestId('intel-detail-name').click();
	await expect(dialog.getByTestId('intel-system-term')).toHaveValue('J122515');
	await expect(dialog.getByTestId('intel-system')).toHaveAttribute('aria-pressed', 'true');
	// Picked on the left it starts over.
	await section.click();
	await expect(rows).toHaveCount(2);
	await expect(dialog.getByTestId('intel-system-detail')).toHaveCount(0);
	await expect(dialog.getByTestId('intel-back')).toHaveCount(0);

	// Back goes to where the link was followed, with the search and what was picked.
	await dialog.getByTestId('intel-term').fill('sunday');
	await expect(rows).toHaveCount(1);
	await rows.first().click();
	await dialog.getByTestId('intel-detail-name').click();
	await expect(dialog.getByTestId('intel-back')).toHaveText('Our intel');
	await dialog.getByTestId('intel-back').click();
	await expect(dialog.getByTestId('intel-term')).toHaveValue('sunday');
	await expect(rows).toHaveAttribute('aria-pressed', 'true');
	await expect(dialog.getByTestId('intel-back')).toHaveCount(0);
	await dialog.getByTestId('intel-noted-name').click();

	// The catalogue says it too, in the row.
	await expect(dialog.getByTestId('intel-system-term')).toHaveValue('J122515');
	await expect(dialog.getByTestId('intel-system')).toHaveCount(1);
	await expect(dialog.getByTestId('intel-system-known')).toHaveText('Farms sites on Sundays');

	// Its search finds an occupier, and an alias while the system is placed.
	const placed = await addSystem(api, mapId, J122515);
	await post('set-occupier', { map_solar_system_id: placed, occupier: 'Wingspan' });
	await post('set-alias', { map_solar_system_id: placed, alias: 'Backdoor' });
	for (const term of ['wingsp', 'backd']) {
		await dialog.getByTestId('intel-system-term').fill(term);
		await expect(dialog.getByTestId('intel-system')).toHaveCount(1);
		await expect(dialog.getByTestId('intel-system-known')).toContainText('Wingspan');
		await expect(dialog.getByTestId('intel-system-alias')).toHaveText('Backdoor');
	}

	// Notes are the members', so a viewer is not offered the section.
	const viewer = await createIdentity(8);
	await grantAccess(mapId, viewer.characterId, 'viewer');
	const ctx = await browser.newContext();
	await ctx.addCookies([
		{ name: 'ws_session', value: viewer.session, domain: 'localhost', path: '/' },
	]);
	const viewerPage = await ctx.newPage();
	await viewerPage.goto(`/maps/${mapId}`);
	await viewerPage.waitForSelector('html[data-hydrated="true"]');
	await viewerPage.getByTestId('intel-trigger').click();
	await expect(viewerPage.getByTestId('intel-section-systems')).toBeVisible();
	await expect(viewerPage.getByTestId('intel-section-intel')).toHaveCount(0);
	await ctx.close();
});

test('intel is edited in the dialog, for a system on the map and one that is not', async ({
	page,
	api,
}) => {
	const mapId = await createMap(api, 'E2E IntelEdit');
	await gotoApp(page, `/maps/${mapId}`);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	const detail = dialog.getByTestId('intel-system-detail');
	const row = dialog.getByTestId('intel-system').filter({ hasText: 'J122515' });
	await dialog.getByTestId('intel-system-term').fill('J122515');
	await row.click();

	await detail.getByTestId('intel-set-status').click();
	await page.getByRole('option', { name: 'Hostile' }).click();
	await expect(detail.getByTestId('intel-set-status')).toContainText('Hostile');
	await detail.getByTestId('intel-set-occupier').fill('Wingspan');
	await detail.getByTestId('intel-set-occupier').press('Enter');
	await expect(row.getByTestId('intel-system-known')).toContainText('Wingspan');

	await detail.getByTestId('intel-edit-notes').click();
	await detail.getByTestId('intel-notes-text').fill('Farms **sites**');
	// Something half written is not lost to a stray Escape.
	await page.keyboard.press('Escape');
	await expect(dialog).toBeVisible();
	await detail.getByTestId('intel-notes-save').click();
	await expect(detail.getByTestId('intel-notes').locator('strong')).toHaveText('sites');

	await detail.getByTestId('intel-edit-callout').click();
	await detail.getByTestId('callout-text').fill('9 docked');
	await detail.getByTestId('callout-save').click();
	await expect(detail.getByTestId('intel-callout')).toContainText('9 docked');

	// On the map it is the same intel, and an edit from here reaches the node.
	await detail.getByTestId('intel-add').click();
	const node = page.getByTestId('system-node').filter({ hasText: 'J122515' });
	await expect(node.getByTestId('callout-icon')).toBeVisible();
	await detail.getByTestId('intel-edit-callout').click();
	await detail.getByTestId('callout-clear').click();
	await expect(detail.getByTestId('intel-callout')).toHaveCount(0);
	await expect(node.getByTestId('callout-icon')).toHaveCount(0);

	// Someone else saves the notes while they are being edited here.
	await detail.getByTestId('intel-edit-notes').click();
	await detail.getByTestId('intel-notes-text').fill('Mine');
	const theirs = await api.post(`/api/maps/${mapId}/intel`, {
		data: {
			map_id: mapId,
			solar_system_id: J122515,
			edit: { field: 'notes', notes: 'Theirs', expected: 'Farms **sites**' },
		},
	});
	expect(theirs.ok()).toBe(true);
	await detail.getByTestId('intel-notes-save').click();
	await detail.getByTestId('notes-conflict').getByRole('button', { name: 'Load theirs' }).click();
	await expect(detail.getByTestId('intel-notes-text')).toHaveValue('Theirs');
});

test('a row has the menu its system has on the map', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E IntelMenu');
	await addSystem(api, mapId, JITA, { x: 200, y: 200 });
	await gotoApp(page, `/maps/${mapId}`);
	// A selection on the map is not what Remove in the dialog is about.
	const canvas = (await page.getByTestId('map-canvas').boundingBox())!;
	const nodes = page.getByTestId('system-node');
	await page.mouse.move(canvas.x + 150, canvas.y + 150);
	await page.mouse.down();
	await page.mouse.move(canvas.x + 450, canvas.y + 300, { steps: 8 });
	await page.mouse.up();
	await expect(nodes.first()).toHaveClass(/bg-amber/);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	const row = dialog.getByTestId('intel-system').filter({ hasText: 'J122515' });
	await dialog.getByTestId('intel-system-term').fill('J122515');
	const menu = page.getByTestId('system-menu');

	// Anywhere on the row, also where nothing is written.
	const box = (await row.boundingBox())!;
	for (const position of [
		{ x: 2, y: 2 },
		{ x: box.width - 2, y: box.height - 2 },
		{ x: box.width * 0.8, y: box.height / 2 },
	]) {
		await row.click({ button: 'right', position });
		await expect(menu).toBeVisible();
		await page.keyboard.press('Escape');
		await expect(menu).toHaveCount(0);
	}
	await expect(dialog).toBeVisible();
	await row.click({ button: 'right' });
	await menu.getByTestId('status-subtrigger').hover();
	await page.getByTestId('status-submenu').getByText('Hostile').click();
	await expect(row.getByLabel('Hostile')).toBeVisible();

	await row.click({ button: 'right' });
	await expect(menu.getByText('Pin')).toHaveCount(0);
	await menu.getByTestId('menu-add-to-map').click();
	await expect(nodes).toHaveCount(2);

	// Drawn now, so it has what a node has.
	await row.click({ button: 'right' });
	await menu.getByText('Pin', { exact: true }).click();
	await expect(menu).toHaveCount(0);
	await row.click({ button: 'right' });
	await menu.getByText('Unpin').click();
	await expect(menu).toHaveCount(0);
	await row.click({ button: 'right' });
	await menu.getByTestId('menu-callout').click();
	await page.getByTestId('callout-dialog').getByTestId('callout-text').fill('9 docked');
	await page.getByTestId('callout-dialog').getByTestId('callout-save').click();
	await expect(row.getByTestId('intel-system-known')).toContainText('9 docked');

	await row.click({ button: 'right' });
	await menu.getByText('Remove', { exact: true }).click();
	await expect(nodes).toHaveCount(1);
	await expect(nodes.first()).toContainText('Jita');
	await expect(dialog).toBeVisible();
});

test('picking a system changes its details over in one go', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E IntelPick');
	// Answers that trickle in, each at its own time.
	const slow = (url: string, ms: number) =>
		page.route(url, async (route) => {
			await new Promise((done) => setTimeout(done, ms));
			await route.continue();
		});
	await slow('**/api/systems/*/layout', 20);
	await slow('**/intel?*solar_system_ids*', 40);
	await slow('**/api/**threat**', 60);

	await gotoApp(page, `/maps/${mapId}`);
	await page.getByTestId('intel-trigger').click();
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-system-term').fill('J1225');
	const rows = dialog.getByTestId('intel-system');
	await expect(rows).toHaveCount(5);

	// The panel waits half a second for them, which a busy machine can outlast. How long is
	// not what this is about, so here it waits for as long as it takes.
	await page.evaluate(() => {
		const real = window.setTimeout.bind(window);
		window.setTimeout = ((run: () => void, ms?: number, ...args: unknown[]) =>
			real(run, ms === 500 ? 60_000 : ms, ...args)) as typeof window.setTimeout;
	});

	// Every state the panel goes through, by the height of what is in it.
	await dialog.getByTestId('intel-detail').evaluate((panel) => {
		const seen: { name: string; height: number; text: string }[] = [];
		(window as unknown as { seen: typeof seen }).seen = seen;
		const look = () => {
			const detail = panel.querySelector<HTMLElement>('[data-testid=intel-system-detail]');
			if (detail) {
				seen.push({
					name: detail.querySelector('h2')?.textContent?.trim() ?? '',
					height: detail.offsetHeight,
					text: detail.textContent ?? '',
				});
			}
			requestAnimationFrame(look);
		};
		look();
	});
	const name = dialog.getByTestId('intel-system-detail').locator('h2');
	for (const system of ['J122515', 'J122524']) {
		await rows.filter({ hasText: system }).click();
		await expect(name).toHaveText(system);
	}
	await page.waitForTimeout(300);
	const seen = await page.evaluate(
		() => (window as unknown as { seen: { name: string; height: number; text: string }[] }).seen,
	);
	expect(seen.filter((s) => s.text.includes('Loading'))).toEqual([]);
	for (const system of ['J122515', 'J122524']) {
		expect(new Set(seen.filter((s) => s.name === system).map((s) => s.height)).size).toBe(1);
	}
});
