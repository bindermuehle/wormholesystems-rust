import { expect, gotoApp, test } from './fixtures';
import { addSystem, createMap } from './arrange';

// A callout is the one line a node shows everyone; the notes icon says there is more to read.

const J122515 = 31001882; // C5 wormhole

test('a callout is set from the node menu, shows on the node and is cleared again', async ({
	page,
	api,
}) => {
	const mapId = await createMap(api, 'E2E Callout');
	await addSystem(api, mapId, J122515, { x: 200, y: 200 });

	await gotoApp(page, `/maps/${mapId}`);
	const node = page.getByTestId('system-node').filter({ hasText: 'J122515' });
	await expect(node.getByTestId('callout-icon')).toHaveCount(0);

	await node.click({ button: 'right' });
	await page.getByTestId('menu-callout').click();
	const dialog = page.getByTestId('callout-dialog');
	// Nothing to save and nothing to clear yet.
	await expect(dialog.getByTestId('callout-save')).toBeDisabled();
	await expect(dialog.getByTestId('callout-clear')).toHaveCount(0);
	await dialog.getByTestId('callout-text').fill('9 docked, 1 scout');
	await dialog.getByRole('radio', { name: '1 hour' }).click();
	await dialog.getByTestId('callout-save').click();
	await expect(dialog).toHaveCount(0);

	// On the node, with what it says, how old it is and how long it has left.
	const icon = node.getByTestId('callout-icon');
	await expect(icon).toBeVisible();
	await icon.hover();
	const tooltip = page.locator('[data-slot="tooltip-content"]');
	await expect(tooltip.getByText('9 docked, 1 scout')).toBeVisible();
	await expect(tooltip.getByText(/just now · (1h|\d+m) left/)).toBeVisible();

	// And on the system's card once it is selected.
	await node.click();
	await expect(page.getByTestId('info-callout')).toContainText('9 docked, 1 scout');

	// The palette finds the system by it.
	await page.keyboard.press('Control+k');
	await page.getByPlaceholder('System, alias, occupier or notes…').fill('docked');
	await expect(page.getByRole('option').filter({ hasText: '9 docked, 1 scout' })).toBeVisible();
	await page.keyboard.press('Escape');

	// The dialog opens on what stands, and clears it.
	await node.click({ button: 'right' });
	await expect(page.getByTestId('menu-callout')).toHaveText(/Edit callout/);
	await page.getByTestId('menu-callout').click();
	await expect(dialog.getByTestId('callout-text')).toHaveValue('9 docked, 1 scout');
	await dialog.getByTestId('callout-clear').click();
	await expect(node.getByTestId('callout-icon')).toHaveCount(0);
});

test('a node says when its system has notes', async ({ page, api }) => {
	const mapId = await createMap(api, 'E2E Notes Icon');
	const id = await addSystem(api, mapId, J122515, { x: 200, y: 200 });

	await gotoApp(page, `/maps/${mapId}`);
	const node = page.getByTestId('system-node').filter({ hasText: 'J122515' });
	await expect(node.getByTestId('notes-icon')).toHaveCount(0);

	// Written elsewhere, it shows up here without a reload.
	await api.post(`/api/maps/${mapId}/systems/set-notes`, {
		data: { map_id: mapId, map_solar_system_id: id, notes: 'Fortizar on planet 4' },
	});
	await expect(node.getByTestId('notes-icon')).toBeVisible();

	await api.post(`/api/maps/${mapId}/systems/set-notes`, {
		data: { map_id: mapId, map_solar_system_id: id, notes: null },
	});
	await expect(node.getByTestId('notes-icon')).toHaveCount(0);
});
