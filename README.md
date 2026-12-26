<div align="center">

<img src="docs/images/logo.svg" width="96" height="96" alt="">

# Peel

**A League of Legends companion that sets your runes, spells and items, and shows only what you need during the game.**

[![Newest version](https://img.shields.io/github/v/release/DanielHosseini/Peel?label=version&color=5aa9ff&labelColor=15171c)](https://github.com/DanielHosseini/Peel/releases/latest)
[![Windows and macOS](https://img.shields.io/badge/for-Windows%20and%20macOS-5aa9ff?labelColor=15171c)](#get-it)

[Website](https://danielhosseini.github.io/Peel/) &nbsp; [Download](https://github.com/DanielHosseini/Peel/releases/latest) &nbsp; [Report a problem](https://github.com/DanielHosseini/Peel/issues)

<img src="docs/images/loading.webp" alt="Peel over the loading screen: ten players as cards with their rank, win rate and how they usually play">

</div>

Peel follows you from the queue to the end of the game. It’s made with ARAM and ARAM Mayhem in mind, and it’s just as much at home on Summoner’s Rift. It’s one small program written in Rust, and it doesn’t need Overwolf.

## Get it

Peel updates itself after this, but never during a champion select or a game.

### Windows 10 or 11

1. Download [`Peel.exe`](https://github.com/DanielHosseini/Peel/releases/latest/download/Peel.exe) and put it in a folder of your own, such as Documents. There is no installer.
2. Open it. The first time, Windows may say that it doesn’t know the program. Click **More info**, then **Run anyway**.
3. If League is in Fullscreen, Peel shows you how to switch to Borderless. Nothing can be drawn over Fullscreen, so Peel opens on your second screen there.

### macOS 13 or newer

1. Open Terminal and paste this line. A download from the browser won’t open, because Peel isn’t registered with Apple.

   ```
   curl -fsSL https://github.com/DanielHosseini/Peel/releases/latest/download/install-mac.sh | bash
   ```

2. Click “Peel can’t see your game” at the top of the window, then **Allow**, and turn on Peel in the list for screen recording. Without it you get no augment letters, health relic countdowns or trinket reminder. The pictures never leave your Mac.
3. Set League’s Window Mode to Borderless.

Nobody has tried Peel on a real Mac yet. If you do, please [say how it went](https://github.com/DanielHosseini/Peel/issues).

## What it does

### Champion select

<img src="docs/images/champion-select.webp" alt="Champion select in Peel, with both teams, combos, a tip against the lane opponent, runes, spells and the usual build">

- Suggests bans for your lane and your team, then picks and counters.
- Puts up to three rune pages, your summoner spells and up to four item pages in League. If you change something yourself, Peel leaves it alone.
- In ARAM and Mayhem it ranks your cards and the bench, and always marks one as the best pick. Click a champion in Peel, and League picks it or swaps to it.

<img src="docs/images/aram.webp" alt="ARAM champion select: Teemo is worth the swap">

### In the game

<table>
<tr>
<td width="50%"><img src="docs/images/overlay-augments.webp" alt="Letters on three Mayhem augments"><br>A letter on every Mayhem augment, for the champion you’re playing. A question mark means that it’s Peel’s own guess.</td>
<td width="50%"><img src="docs/images/overlay-dead.webp" alt="An item to buy with the reason, and item gold per lane"><br>Items that help against these enemies, and why. While you’re dead you also see who’s ahead.</td>
</tr>
<tr>
<td><img src="docs/images/overlay-relics.webp" alt="Countdowns on health relics on the minimap"><br>Countdowns for ARAM’s health relics, right where they lie on the minimap.</td>
<td><img src="docs/images/overlay-objectives.webp" alt="Baron in 12 seconds"><br>Reminders before dragons, Void Grubs, Rift Herald and Baron.</td>
</tr>
<tr>
<td><img src="docs/images/overlay-benchmark.webp" alt="1.2k ahead against Darius"><br>You against your lane opponent, live. In ARAM it’s against their average.</td>
<td><img src="docs/images/overlay-trinket.webp" alt="Ward ready"><br>A nudge when your ward is back, and which ability to level next.</td>
</tr>
</table>

You can turn off every part in Settings. `Ctrl + Shift + X` hides the whole overlay and brings it back, and Space hides the loading screen cards.

### Between games

<img src="docs/images/matchups.webp" alt="Ahri’s page, with every opponent on one line from hard to easy">

- A page about every champion: builds, matchups, a clip of every ability, combos on video, win rates over ten patches, and what the pros buy.
- Tier lists for ranked, ARAM and ARAM Mayhem, and Riot’s patch notes.
- Every game you played, with the gold lead by minute, a map of where people died, what went well and what to work on.

<sub>The champion page shows the real numbers of patch 26.24. The other pictures show made-up games and players.</sub>

## What it never does

- **Read or change the game’s memory.** Peel uses what League itself shares with other programs, and the picture on your screen.
- **Track enemy ultimates or summoner spells, or show win rates of augments.** Riot forbids both.
- **Ban, pick or swap by itself.** Your champion only changes when you click one.

## Your data

- Your settings and games are in one file on your own computer. On Windows it’s `%APPDATA%\gg.peelapp\peel.db`. The names of people you play with aren’t saved.
- While a Summoner’s Rift game loads, Peel looks up the other players’ ranked records on OP.GG by their Riot ID. You can turn that off in Settings. Your own name is never sent.
- There is no account, no ads and no tracking.

## Where the numbers come from

| What | From |
|---|---|
| Win rates, counters, runes, builds, augment letters | [OP.GG](https://op.gg). Some ARAM win rates are from [Mobalytics](https://mobalytics.gg), and the Mayhem ones from [arammayhem.com](https://arammayhem.com) |
| Your draft, ranks, games and mastery | The League client on your computer |
| Champions, items, pictures, clips and patch notes | Riot Games and [CommunityDragon](https://communitydragon.org) |
| Pro games | [Leaguepedia](https://lol.fandom.com), CC BY-SA 3.0 |

## Build it yourself

You need [Node](https://nodejs.org) 22, [pnpm](https://pnpm.io) 10 and [Rust](https://rustup.rs).

```
pnpm install
pnpm app                      # development
pnpm portable                 # Peel.exe, in this folder
pnpm check                    # Svelte and TypeScript
cd src-tauri && cargo test    # all tests
```

- `pnpm dev` and `http://127.0.0.1:1420/?demo=pick` (or `ban`, `locked`, `aram`, `game`) show the screens with sample data, without League.
- On a Mac, `pnpm build && bash scripts/mac.sh` builds the app and puts it in Applications.

| Folder | What’s in it |
|---|---|
| `src-tauri/src` | The program. `advise.rs` makes every recommendation, `engine.rs` follows the client and the game, and `lcu.rs` talks to League |
| `src-tauri/tests` | Tests, with a pretend League client for whole champion selects |
| `src` | The two windows, in Svelte |
| `docs` | The website |

### Releases

**Release files** under Actions builds Peel for Windows, Mac or both, and leaves the files in a draft. `pnpm release` then signs the draft with a key that isn’t on GitHub and publishes it. Peel only updates to files with that signature. You can check that a file was built here, from this code:

```
gh attestation verify Peel.exe --repo DanielHosseini/Peel
```

## Legal

The code is here so that you can see what Peel does. It has no open source licence.

Peel isn’t endorsed by Riot Games and doesn’t reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
