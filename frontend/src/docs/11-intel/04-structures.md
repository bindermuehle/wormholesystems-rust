---
title: Structures
---

# Structures

The **Structures** card has two lists, switched in its header. It remembers which one you picked.

## This system

Every structure known in the system you have selected: what the map has written down, what
members' corporations own there, where you left items yourself, and the ones EVE lists as
public. Each shows its owner, whether it is still alive and where that is known from.

- **Click** one to read about it and edit it in the Intel dialog.
- **The plus on a row** adds one to the map that it does not have yet. A structure marked **Only you** is one you have items in, and nobody else sees it until you add it or [share all of yours](#sharing-is-yours-to-turn-on).
- **Right-click** one to mark it as gone, remove it from the map, or watch it with your own items.
- **The plus in the header** writes one down by hand, in the selected system.
- **Paste a structure's link** from EVE's chat anywhere on the map, and the form opens with it filled in.

[Looking things up](/documentation/intel/looking-things-up) has more on how the map knows
that a structure is still alive, and how to watch one by leaving an item in it.

## Ours

What members share about their corporations' structures: who is shooting what, and what runs
out of fuel next. It is the same information EVE sends to a director in game, put where the
whole group can see it.

Each row names the structure, its system with the map's alias if it has one, the region
and the jumps from your route origin, and answers a right-click with the system's menu like
every other list. The header has a search field (structure, system, alias, region,
corporation or attacker) and three switches to hide attacks, fuel or routine changes.

## Sharing is yours to turn on

Nothing is shared by default. Each member decides, per map, with two switches behind the
share button in the card's header, or in Settings, Mapping:

- **Share my corporations' structures**: attacks and fuel, the list under **Ours**. Turn it off and the map forgets what it knew through you.
- **Share the structures I have items in**: every structure you left something in, whoever owns it, and whether it is still alive. New ones show up by themselves, and so does one you only just docked a ship in, until you undock. Nobody sees whose items they are, or what. Turn it off and they leave the map again, except the ones somebody has written about or you added yourself.

This matters because access to a map is given, not asked for: anyone can add your
corporation to their map. Until you turn sharing on for that map, it sees nothing of yours.

Only members and above see the card's contents. Viewers and share links do not.

## What is read

Your items are read with the **Assets** permission. Sharing your corporations' structures reads with each of your characters that granted one of two optional permissions,
from [the characters settings page](/documentation/getting-started/connecting-your-character):

| Permission                 | What the map gets                                                              |
| -------------------------- | ------------------------------------------------------------------------------ |
| **Notifications**          | Attacks, reinforcements and losses, and EVE's own low-fuel warnings.           |
| **Corporation structures** | The fuel timer of every Upwell structure, so the map can warn days in advance. |

A character shares only what it can see in game. Notifications about structures go to
characters with the corporation roles that receive them, and the structure list needs the
**Station Manager** role. A member with neither shares nothing, even with the switch on.

Only notifications about structures are kept. Everything else a character receives is
ignored.

## What it covers

| Structure                   | Attacks | Fuel                                    |
| --------------------------- | ------- | --------------------------------------- |
| Upwell structures           | yes     | timer, plus EVE's warning and low power |
| Control towers (POS)        | yes     | EVE's own warning when the bay runs low |
| Customs offices             | yes     | nothing to fuel                         |
| Skyhooks and mercenary dens | yes     | nothing to fuel                         |
| Metenox moon drills         | yes     | EVE's low-reagent warnings              |

EVE caches a character's notifications for ten minutes, so an attack shows up within about
that long. Several sharing members in one corporation shorten the wait: they are read in
turn, so three of them see it within about three minutes. Fuel timers are read hourly.

## Unanchoring

A structure being unanchored counts down in its row, and leaves the list when it is done.
EVE sends a notification when unanchoring starts but none when it is over, so the map
notices by the structure missing from the corporation's list. That takes up to about an
hour, and needs the **Corporation structures** permission.

## Other people's structures

Enemy structures, and how to tell that one is still alive, are in the Intel dialog under
[Structures](/documentation/intel/looking-things-up).

## Alerts

An attack that just happened shows as a notice on the map for every member who has it
open. To hear about it in Discord, a manager adds one of the two structure
[alerts](/documentation/intel/alerts): **Structure attacks and changes**, or **Structure
fuel** with the number of days of warning you want. Each lets you tick which events it
speaks about.
