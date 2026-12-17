import type { Locator } from '@playwright/test';

import { expect, gotoApp, test } from './fixtures';
import { addSystem, createMap, listPublicly } from './arrange';
import { E2E_CHARACTER_ID, withDb } from './db';

// Structures in the intel dialog: written down by hand, and found through the items left in
// them. What ESI answers and what is made of it are the Rust tests' business.

/** What the asset watch would have stored: an item in a structure EVE does not name. */
async function leaveItem(structureId: number, missing: string | null = null) {
	await withDb((db) =>
		db.query(
			`insert into asset_structures (character_id, structure_id, item_ids, missing_at, missing)
			 values ($1, $2, '{1}', case when $3::text is not null then now() end, $3)
			 on conflict (character_id, structure_id) do update set
			     missing_at = excluded.missing_at, missing = excluded.missing`,
			[E2E_CHARACTER_ID, structureId, missing],
		),
	);
}

test('writes a structure down, edits it, and takes it off again', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureIntel');
	await withDb((db) =>
		db.query(
			`insert into corporations (id, name, ticker) values (98177003, 'E2E Evictors', 'E2EEV')
			 on conflict do nothing`,
		),
	);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	await expect(dialog.getByTestId('structures-list')).toContainText('Nothing written down yet');

	await dialog.getByTestId('structures-add').click();
	const form = dialog.getByTestId('structure-form');
	// It has to be somewhere.
	await expect(form.getByTestId('structure-save')).toBeDisabled();
	await form.getByTestId('system-picker-system').click();
	await page.getByPlaceholder('Search…').fill('J122515');
	await page.getByTestId('picker-result').first().click();
	await form.getByTestId('structure-type').click();
	await page.getByRole('option', { name: 'Fortizar' }).click();
	await form.getByTestId('structure-name').fill('Evil Lair');
	await form.getByTestId('structure-owner').click();
	await page.getByTestId('structure-owner-search').fill('E2E Evictors');
	await page.getByTestId('organization-result').filter({ hasText: 'E2E Evictors' }).click();
	await expect(form.getByTestId('structure-owner')).toContainText('E2E Evictors [E2EEV]');
	await form.getByTestId('structure-notes').fill('Timer at **downtime**');
	// Half written, so neither Escape nor another row drops it.
	await page.keyboard.press('Escape');
	await expect(form).toBeVisible();
	await form.getByTestId('structure-save').click();

	const detail = dialog.getByTestId('structure-detail');
	await expect(detail).toContainText('Evil Lair');
	await expect(detail).toContainText('Fortizar');
	await expect(detail.getByTestId('structure-owned-by')).toContainText('E2E Evictors');
	await expect(detail.locator('strong')).toHaveText('downtime');
	await expect(rows).toHaveCount(1);
	await expect(rows).toContainText('J122515');
	await expect(rows.getByTestId('structures-status')).toHaveText('Unconfirmed');
	await rows.getByTestId('structures-status').hover();
	await expect(page.locator('[data-slot="tooltip-content"]')).toContainText('Nothing tells');
	// What to do about that.
	await detail.getByTestId('structure-tracking-tip').click();
	await expect(page.getByTestId('structure-tracking-steps')).toContainText('cargo deposit');
	await expect(page.getByTestId('structure-tracking-share')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(page.getByTestId('structure-tracking-steps')).toBeHidden();
	await expect(detail).toBeVisible();

	await detail.getByTestId('structure-edit').click();
	await form.getByTestId('structure-gone').click();
	await form.getByTestId('structure-save').click();
	await expect(detail.getByTestId('structure-standing')).toContainText('Marked as gone');
	await expect(rows.getByTestId('structures-status')).toHaveText('Gone');

	await dialog.getByTestId('structures-term').fill('evictors fortizar');
	await expect(rows).toHaveCount(1);
	await dialog.getByTestId('structures-term').fill('keepstar');
	await expect(rows).toHaveCount(0);
	await dialog.getByTestId('structures-term').clear();

	// Its system is a link there and back.
	await detail.getByTestId('structure-system').click();
	await expect(dialog.getByTestId('intel-system-detail')).toContainText('J122515');
	await dialog.getByTestId('intel-back').click();
	await expect(detail).toContainText('Evil Lair');

	await detail.getByTestId('structure-remove').click();
	await expect(rows).toHaveCount(0);
});

test('a structure with your items in it is yours to share', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureSeeds');
	const structureId = 1_040_000_000_000 + mapId;
	await leaveItem(structureId);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	await expect(dialog.getByTestId('structures-list')).toContainText('Nothing written down yet');

	await dialog.getByTestId('structures-view').getByText('Tracked by me').click();
	await expect(dialog.getByTestId('asset-readers')).toBeVisible();
	// The database outlives a run, so this is one among others.
	await dialog.getByTestId('structures-term').fill(String(structureId));
	await expect(rows).toHaveCount(1);
	await expect(rows).toContainText('Unnamed');
	await rows.click();
	await expect(dialog.getByTestId('structure-link-hint')).toContainText('into a chat window');
	await dialog.getByTestId('structure-share').click();

	const detail = dialog.getByTestId('structure-detail');
	await expect(detail.getByTestId('structure-link-hint')).toContainText('name, system, or type');
	await expect(detail.getByTestId('structure-standing')).toContainText('Alive');
	await detail.getByTestId('structure-edit').click();
	const form = dialog.getByTestId('structure-form');
	await form.getByTestId('structure-name').fill('Seeded one');
	await form.getByTestId('structure-save').click();
	await expect(rows).toContainText('Seeded one');

	// The items went to asset safety, and the list says so.
	await leaveItem(structureId, 'asset_safety');
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	await dialog.getByTestId('intel-section-structures').click();
	await expect(rows.getByTestId('structures-status')).toHaveText('Gone');
	await rows.click();

	// Taking the items back leaves what was written down.
	await detail.getByTestId('structure-unshare').click();
	await expect(rows.getByTestId('structures-status')).toHaveText('Unconfirmed');
	await expect(rows).toContainText('Seeded one');
});

test('every structure with your items in it can be shared at once', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureShareAll');
	const structureId = 1_045_000_000_000 + mapId;
	const name = `Shared one ${mapId}`;
	await leaveItem(structureId);
	await withDb((db) =>
		db.query(
			`update asset_structures set name = $2, described_at = now(), solar_system_id = 31001882
			 where structure_id = $1`,
			[structureId, `J122515 - ${name}`],
		),
	);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const view = dialog.getByTestId('structures-view');
	await view.getByText('Tracked by me').click();
	await expect(dialog.getByTestId('structure-tracking-tip')).toBeVisible();
	const sharing = dialog.getByTestId('setting-asset_structures_shared');
	await sharing.click();
	await expect(sharing).toBeChecked();

	// It is on the map's list, with nothing written down for it.
	await view.getByText('Map intel').click();
	const rows = dialog.getByTestId('structures-row').filter({ hasText: name });
	await expect(rows).toHaveCount(1);
	await expect(rows.getByTestId('structures-status')).toHaveText('Alive');
	await rows.click();
	const detail = dialog.getByTestId('structure-detail');
	await expect(detail.getByTestId('structure-remove')).toHaveCount(0);
	await expect(detail.getByTestId('structure-shared-by-me')).toContainText('every structure');

	// Until somebody writes something, which stays on the map.
	await detail.getByTestId('structure-edit').click();
	const form = dialog.getByTestId('structure-form');
	await form.getByTestId('structure-notes').fill('Two Nags inside');
	await form.getByTestId('structure-save').click();
	await expect(detail).toContainText('Two Nags inside');
	await expect(detail.getByTestId('structure-remove')).toBeVisible();

	await view.getByText('Tracked by me').click();
	await sharing.click();
	await expect(sharing).not.toBeChecked();
	await view.getByText('Map intel').click();
	await expect(dialog.getByTestId('structures-row')).toHaveCount(1);
	await expect(rows.getByTestId('structures-status')).toHaveText('Unconfirmed');
});

/** Paste text into an element, as the browser would hand it over. */
async function paste(target: Locator, text: string) {
	await target.evaluate((el, text) => {
		const clipboardData = new DataTransfer();
		clipboardData.setData('text/plain', text);
		el.dispatchEvent(
			new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }),
		);
	}, text);
}

test('a link from chat writes a structure down and waits for an item', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureLink');
	const structureId = 1_050_000_000_000 + mapId;
	const line = `[19:28:46] A Pilot > <url=showinfo:35833//${structureId}>J122515 - Welcome to the Hoot</url>`;
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	await expect(dialog.getByTestId('structures-list')).toContainText('Nothing written down yet');

	await paste(dialog, line);
	const form = dialog.getByTestId('structure-form');
	await expect(form.getByTestId('structure-linked')).toBeVisible();
	await expect(form.getByTestId('structure-name')).toHaveValue('J122515 - Welcome to the Hoot');
	await expect(form.getByTestId('structure-type')).toContainText('Fortizar');
	await expect(form.getByTestId('system-picker-system')).toContainText('J122515');
	await form.getByTestId('structure-save').click();
	const detail = dialog.getByTestId('structure-detail');
	await expect(detail.getByTestId('structure-standing')).toContainText('Waiting');

	// The same link again goes to the entry there is, from the list and from a new form.
	await dialog.getByTestId('structures-add').click();
	await paste(form.getByTestId('structure-link'), line);
	await expect(form).toBeHidden();
	await expect(detail).toContainText('Welcome to the Hoot');
	await expect(rows).toHaveCount(1);

	await leaveItem(structureId);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	await dialog.getByTestId('intel-section-structures').click();
	await expect(rows.getByTestId('structures-status')).toHaveText('Alive');
});

test('a link can be added later, and only the right one', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureRelink');
	const link = (id: number) => `<url=showinfo:35833//${id}>J122515 - From the link</url>`;
	const structureId = 1_060_000_000_000 + mapId;
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	await dialog.getByTestId('structures-add').click();
	const form = dialog.getByTestId('structure-form');
	await form.getByTestId('system-picker-system').click();
	await page.getByPlaceholder('Search…').fill('J122515');
	await page.getByTestId('picker-result').first().click();
	await form.getByTestId('structure-name').fill('Evil Lair');
	await form.getByTestId('structure-save').click();

	const detail = dialog.getByTestId('structure-detail');
	await detail.getByTestId('structure-edit').click();
	await form.getByTestId('structure-link').fill('Evil Lair');
	await expect(form.getByTestId('structure-link-problem')).toContainText('not a link');
	await paste(form.getByTestId('structure-link'), link(structureId));
	await expect(form.getByTestId('structure-linked')).toBeVisible();
	// What was written stays.
	await expect(form.getByTestId('structure-name')).toHaveValue('Evil Lair');
	await form.getByTestId('structure-save').click();
	await expect(detail.getByTestId('structure-standing')).toContainText('Waiting');

	await detail.getByTestId('structure-edit').click();
	await paste(form.getByTestId('structure-name'), link(structureId + 1));
	await expect(form.getByTestId('structure-link-problem')).toContainText('another structure');
});

test('a link names the unnamed structure it belongs to', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureNaming');
	const structureId = 1_070_000_000_000 + mapId;
	const link = (id: number, name: string) => `<url=showinfo:35833//${id}>J122515 - ${name}</url>`;
	await leaveItem(structureId);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	const detail = dialog.getByTestId('structure-detail');
	const form = dialog.getByTestId('structure-form');
	await dialog.getByTestId('structures-view').getByText('Tracked by me').click();
	await dialog.getByTestId('structures-term').fill(String(structureId));
	await rows.click();
	await dialog.getByTestId('structure-share').click();
	await expect(detail).toContainText('Unnamed structure');

	// Another structure's link does not end up on this one.
	await paste(dialog, link(structureId + 1, 'Wrong one'));
	await expect(form.getByTestId('structure-linked')).toContainText('not the one you had open');
	await form.getByRole('button', { name: 'Cancel' }).click();

	// Its own finds it, with nothing picked.
	await paste(dialog, link(structureId, 'Named now'));
	await expect(form.getByTestId('structure-name')).toHaveValue('J122515 - Named now');
	await expect(form.getByTestId('system-picker-system')).toContainText('J122515');
	await form.getByTestId('structure-save').click();
	await expect(detail).toContainText('Named now');
	await expect(detail).toContainText('Fortizar');
	await expect(detail.getByTestId('structure-link-hint')).toHaveCount(0);
	await expect(rows).toHaveCount(1);

	// The viewer's own list calls it that as well.
	await dialog.getByTestId('structures-view').getByText('Tracked by me').click();
	await dialog.getByTestId('structures-term').fill(String(structureId));
	await expect(rows).toContainText('Named now');
});

test('a link pasted on an entry without one goes to it', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructurePasteOn');
	const structureId = 1_080_000_000_000 + mapId;
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	await dialog.getByTestId('structures-add').click();
	const form = dialog.getByTestId('structure-form');
	await form.getByTestId('system-picker-system').click();
	await page.getByPlaceholder('Search…').fill('J122515');
	await page.getByTestId('picker-result').first().click();
	await form.getByTestId('structure-save').click();
	const detail = dialog.getByTestId('structure-detail');
	await expect(detail.getByTestId('structure-link-hint')).toContainText('what it is called');

	await paste(dialog, `<url=showinfo:35833//${structureId}>J122515 - Pasted on</url>`);
	await expect(form.getByTestId('structure-name')).toHaveValue('J122515 - Pasted on');
	await form.getByTestId('structure-save').click();
	await expect(detail).toContainText('Pasted on');
	await expect(dialog.getByTestId('structures-row')).toHaveCount(1);
});

test('an owner nobody has met is looked up in EVE', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureOwner');
	// From an earlier run: it has to be unknown again.
	await withDb((db) =>
		db.query(
			'update map_structures set owner_corporation_id = null where owner_corporation_id = 98177002',
		),
	);
	await withDb((db) => db.query('delete from corporations where id = 98177002'));
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	await dialog.getByTestId('structures-add').click();
	const form = dialog.getByTestId('structure-form');
	const results = page.getByTestId('organization-result');
	await form.getByTestId('structure-owner').click();
	const search = page.getByTestId('structure-owner-search');
	await search.fill('e2e looked');
	// Part of a name takes a permission this character has not granted.
	await expect(page.getByTestId('grant-search-eve')).toBeVisible();
	await expect(results).toHaveCount(0);
	await search.fill('e2e looked up corp');
	await expect(results).toHaveCount(1);
	// The keyboard is enough.
	await page.keyboard.press('Enter');
	await expect(form.getByTestId('structure-owner')).toContainText('E2E Looked Up Corp [E2ELK]');

	// Known from now on, so a part of it does.
	await form.getByTestId('structure-owner').click();
	await search.fill('looked up');
	await expect(results).toHaveCount(1);
});

test('an owner who is on the map is marked as friendly', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructureFriends');
	await withDb((db) =>
		db.query(
			`insert into corporations (id, name, ticker)
			 values (98177020, 'E2E Friends', 'E2EFR'), (98177021, 'E2E Strangers', 'E2EST')
			 on conflict do nothing`,
		),
	);
	await withDb((db) =>
		db.query(
			`insert into map_access (map_id, subject_type, subject_id, role)
			 values ($1, 'corporation', 98177020, 'viewer')`,
			[mapId],
		),
	);
	for (const id of [98177020, 98177021]) {
		const added = await api.post(`/api/maps/${mapId}/structure-intel/add`, {
			data: {
				map_id: mapId,
				fields: { solar_system_id: 31001882, owner: { kind: 'corporation', id }, gone: false },
			},
		});
		expect(added.ok()).toBe(true);
	}
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	await expect(rows).toHaveCount(2);
	await expect(rows.getByTestId('friendly-mark')).toHaveCount(1);
	await dialog.getByTestId('structures-term').fill('friendly');
	await expect(rows).toHaveCount(1);
	await rows.click();
	await expect(dialog.getByTestId('structure-owned-by')).toContainText('E2E Friends');
	await expect(dialog.getByTestId('structure-owned-by').getByTestId('friendly-mark')).toBeVisible();
});

test('a public structure is found, sorted and added', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E StructurePublic');
	const first = 1_090_000_000_000 + mapId * 10;
	await listPublicly([
		{ id: first, name: `Jita - Beta ${mapId}`, system: 30000142 },
		{ id: first + 1, name: `J122515 - Alpha ${mapId}`, system: 31001882, type: 35833 },
	]);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	await dialog.getByTestId('intel-section-structures').click();
	const rows = dialog.getByTestId('structures-row');
	await dialog.getByTestId('structures-view').getByText('Public docking').click();
	await dialog.getByTestId('structures-term').fill(String(mapId));
	await expect(rows).toHaveCount(2);
	await expect(rows.first()).toContainText('Alpha');
	await dialog.getByTestId('structures-sort-name').click();
	await expect(rows.first()).toContainText('Beta');
	await dialog.getByTestId('structures-sort-type').click();
	await expect(rows.first()).toContainText('Astrahus');

	// Nothing is on this tab yet.
	await dialog.getByTestId('structures-nearby').click();
	await expect(rows).toHaveCount(0);
	await dialog.getByTestId('structures-nearby').click();

	await rows.first().click();
	await dialog.getByTestId('structure-add-public').click();
	const detail = dialog.getByTestId('structure-detail');
	await expect(detail).toContainText(`Jita - Beta ${mapId}`);
	await expect(detail.getByTestId('structure-sources')).toContainText('Public list');
	// Adding it says nothing about the viewer's own items.
	await expect(detail.getByTestId('structure-unshare')).toHaveCount(0);
	await expect(rows).toHaveCount(1);
	await expect(rows.getByTestId('structures-status')).toHaveText('Alive');
	await expect(rows.getByTestId('structures-source')).toHaveText('Public list');

	// Off EVE's list, and the map says so.
	await withDb((db) =>
		db.query("update public_structures set listed_at = now() - interval '1 day' where id = $1", [
			first,
		]),
	);
	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	await dialog.getByTestId('intel-section-structures').click();
	await expect(rows.getByTestId('structures-status')).toHaveText('Unlisted');
	await expect(rows).toContainText('Beta');
});

test('the systems lists mark who has structures, and the details name them', async ({
	page,
	api,
}) => {
	const mapId = await createMap(api, 'E2E StructureMarks');
	// Nobody else's: the database outlives a run, and public ones are on every map.
	const J114008 = 31000763;
	await withDb((db) =>
		db.query('delete from public_structures where solar_system_id = $1', [J114008]),
	);
	await listPublicly([
		{ id: 1_110_000_000_000 + mapId, name: 'J114008 - Open House', system: J114008 },
	]);
	const write = async (path: string, data: Record<string, unknown>) =>
		expect(
			(await api.post(`/api/maps/${mapId}/${path}`, { data: { map_id: mapId, ...data } })).ok(),
		).toBe(true);
	const at = { solar_system_id: J114008, type_id: 35833, owner: null, notes: null };
	await write('structure-intel/add', { fields: { ...at, name: 'Evil Lair', gone: false } });
	await write('structure-intel/add', { fields: { ...at, name: 'Rubble', gone: true } });
	const placed = await addSystem(api, mapId, J114008);
	await write('systems/set-notes', { map_solar_system_id: placed, notes: 'Busy' });

	await gotoApp(page, `/maps/${mapId}`);
	await page.keyboard.press('Control+i');
	const dialog = page.getByTestId('intel-dialog');
	const mark = dialog.getByTestId('intel-system-structures');
	await dialog.getByTestId('intel-system-term').fill('J11400');
	const row = dialog.getByTestId('intel-system').filter({ hasText: 'J114008' });
	// What is gone is not there any more.
	await expect(row.getByTestId('intel-system-structures')).toHaveAttribute(
		'aria-label',
		'2 structures',
	);
	await mark.hover();
	await expect(page.locator('[data-slot="tooltip-content"]')).toHaveText('2 structures');
	await expect(mark).toHaveCount(1);

	await row.click();
	const here = dialog.getByTestId('intel-detail-structure');
	await expect(here).toHaveCount(3);
	await expect(here.nth(0)).toContainText('Evil Lair');
	await expect(here.nth(1)).toContainText('Gone');
	await expect(here.nth(2)).toContainText('Open House');
	await expect(here.nth(2)).toContainText('Public');

	// Each leads to the structure, and back.
	await here.nth(0).click();
	await expect(dialog.getByTestId('structure-detail')).toContainText('Evil Lair');
	await dialog.getByTestId('intel-back').click();
	await expect(dialog.getByTestId('intel-system-term')).toHaveValue('J11400');
	await here.nth(2).click();
	await expect(dialog.getByTestId('structure-add-public')).toBeVisible();
	await dialog.getByTestId('intel-back').click();

	// What the map wrote down about systems has them too.
	await dialog.getByTestId('intel-section-intel').click();
	await expect(mark).toHaveAttribute('aria-label', '2 structures');
	await dialog.getByTestId('intel-noted-system').click();
	await expect(here).toHaveCount(3);
});
