---
title: Looking things up
---

# Looking things up

The **Intel** button next to the search, or `Cmd+I` (`Ctrl+I`), opens one place to look up wormhole space and everything your map has written down. Pick a section on the left, filter at the top, and click a row to read about it on the right.

**Open in Intel** in a system's right-click menu takes you straight to that system: a wormhole system under Wormhole systems, any other under Our intel, where members see what the map knows about it.

Closing it keeps your search, so you can check the chain and come back.

Some things lead to another section, like a static to its wormhole type. The arrow at the top (or `Alt+Left`) then takes you back to where you were, with the same search and the same system picked. Picking a section on the left starts it over.

## Wormhole systems

Finds wormhole systems by what they are. The search takes part of a name, and for members also the occupier or the system's alias on the tab you are on:

- **Class**: pick as many as you like, and a system in any of them shows up.
- **Statics to**: a system has to have **every** static you pick. `C5` and `C3` finds the systems with both.
- **Effect**, **Shattered** and **Threat**, which comes from the [threat analysis](/documentation/intel/threat-analysis).

Each row also has the number of planets and moons and the system's diameter in AU.

Next to each system is what your map has on it: its status, its alias, the occupier, and the callout or the start of the notes. A building in front of that means there are structures in the system; point at it to see how many. Members and above see this.

A picked system shows its statics, its effect with every bonus, who is active there, and what your map knows about it, with the structures in it. Click one to read about it. They are the same ones the Structures card lists for a system, so some may be public, or only yours to see. **Add to map** places it, and a right-click on a row has the same menu as the system on the map. **Remove** there only takes off that one system, whatever is selected on the map.

## System layout

Every system you pick comes with a picture of it from above, with north up like on the in-game map: the star in the middle and the planets on their orbits, with each planet's distance from the star in AU, its diameter and its number of moons in the list below. Point at a planet to find it in the list, or the other way round.

Directions are true, but near orbits are drawn further apart so you can tell them from each other. **To scale** shows the real distances, and stays the way you leave it.

## Editing intel

A picked system's status, occupier, callout and notes can be changed right there, whether or not it is on the map. Status and occupier save as you set them; the callout and the notes have a save button. It is the same intel the map shows, and undo takes it back like any other change. This takes the member role.

## Our intel

Every system your map has [notes](/documentation/organizing-your-map/aliases-and-occupier), an occupier, a callout or a status on, with the latest change first. Systems that have left the map are in here too, since what you wrote about them stays.

The search looks at the system's name and alias, the occupier, the callout and the text of the notes. Click a wormhole system's name, in the list or next to it, to open it under Wormhole systems. Members and above see this section, the same as the notes.

## Structures

Structures worth remembering, whoever owns them, with their system, owner and notes. **Add structure** writes one down by hand or from its link, and the structures members [share from their corporations](/documentation/intel/structures) are listed along with them. Members and above see this section, and undo takes a change back like any other.

An owner who is on this map is marked as friendly. That is every corporation and alliance with access, and those of the pilots and corporations with access. There is nothing to set up, and searching for `friendly` finds them.

There are three lists, each a table you can sort by clicking a column header:

- **Map intel** is what the map knows, for every member.
- **Tracked by me** is where you left something, which only you see.
- **Public docking** is every structure EVE lists as open to anyone. **In systems on the map** leaves only those in a system on the tab you are on, and **Add to this map** puts one on the map's list, to write notes on and to keep an eye on.

### Where it comes from

The **Source** column says what the map goes by. Point at it to read how that works, or pick the structure to see all of it under **How we know**:

| Source          | Means                                                                                                      |
| --------------- | ---------------------------------------------------------------------------------------------------------- |
| **Items**       | Members left items in it, and EVE keeps those on their asset list for as long as it exists.                |
| **Public list** | It is, or was, on EVE's list of public structures, which is read once an hour.                             |
| **Docking**     | EVE told a member's character its name, system, type and owner, which it only does for those who may dock. |
| **Corporation** | A member shares their corporation's structures with the map.                                               |
| **Members**     | Someone wrote it down, and nothing in EVE confirms it.                                                     |

### Knowing that one is still alive

A public structure is alive for as long as it is on EVE's list. For any other it takes an item.

Leave an item in a structure and it stays on your asset list for as long as the structure does, also when its owners never let you dock. With the optional **Assets** permission the app reads that list once an hour, and **Tracked by me** shows every structure you have something in. Only you see that list. What is kept is which structures they are, never what you own.

The quickest way to set this up:

1. Put any item into the structure. You don't need docking rights: within 10 km, right-click it, open its cargo deposit, drag the item in and press **Transfer**. That does not work while you are cloaked or have a weapons timer. Take something worthless, since you can't just pick it up again where you can't dock.
2. Drag the structure into chat, send it, and copy the line.
3. Paste it anywhere in this section. The link fills in name, type and system.

Once you save, the map sees whether your items are still in there. The link does not say who owns it, so pick the corporation or alliance yourself. Start typing a name or ticker: the ones the app has met show up at once, and EVE is asked for the rest. That takes the full name, or only part of it if you grant the optional **Search** permission.

The order does not matter: without an item it says **Waiting** until one shows up.

**Add to this map** puts one from your own list on the map's. To not do that one by one, turn on **Share the structures I have items in** above that list: the map then has all of them, new ones included, for as long as the switch is on. Once somebody writes something about one, it stays.

Members then see one of these, though not whose items say so:

| Shows               | Means                                                                                                                                                                                                  |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Alive**           | The items are there, or it is on EVE's public list.                                                                                                                                                    |
| **Last seen**       | It was there, but nobody has been able to read the items since.                                                                                                                                        |
| **Gone**            | The items went to asset safety, or a member marked it as gone.                                                                                                                                         |
| **Items lost**      | The items no longer exist. In wormhole space, where there is no asset safety, that is how a destroyed structure looks. So does a ship that undocked and was lost, so leave something you will not use. |
| **Items taken out** | You moved them, so they say nothing about the structure any more.                                                                                                                                      |
| **Unlisted**        | It was on EVE's public list and no longer is: it is gone, or its owner closed it to the public.                                                                                                        |
| **Waiting**         | You pasted its link, but none of your items have been seen in it yet.                                                                                                                                  |
| **Unconfirmed**     | It is not public, and nobody with items in it has shared them.                                                                                                                                         |

EVE gives a structure's name, system and owner only to pilots who may dock there. If you grant **Structure names** as well, the app asks for them while you still can, and they stay known after you are locked out. Otherwise they show as **Unnamed**.

What EVE tells your characters goes to you and the maps you share the structure with, nobody else. So an unnamed structure stays unnamed even if somebody on another map knows it.

### Naming an unnamed one

Its link says what it is, whether or not you may dock: drag the structure into chat, send it, copy the line and paste it in this section. You don't have to know which entry it belongs to, since the link finds its own, and it only fills in what is blank. Save, and it has its name on the map and under **Tracked by me**.

One written down by hand can be given its link the same way: open it and paste. If the link is for another system or type, it becomes a new entry instead. You can also edit a structure and type everything in.

**Stop** on the structure takes your items back out of it. What the map wrote down stays.

## Wormhole types

Every wormhole code with where it is found, where it leads, the mass it takes and how long it lasts. Filter by either end or by ship size, and click a column header to sort.

**Static in … systems** on a picked type lists the systems that have it as a static.
