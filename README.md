<div align="center">

<img src="docs/images/logo.svg" width="96" height="96" alt="">

# Peel

**A League of Legends companion that sets your runes, spells and items, and tells you who to take in ARAM.**

[![Newest version](https://img.shields.io/github/v/release/DanielHosseini/Peel?label=version&color=5aa9ff&labelColor=15171c)](https://github.com/DanielHosseini/Peel/releases/latest)
[![Windows and macOS](https://img.shields.io/badge/for-Windows%20and%20macOS-5aa9ff?labelColor=15171c)](#download)

[Website](https://danielhosseini.github.io/Peel/) &nbsp; [Download](https://github.com/DanielHosseini/Peel/releases/latest) &nbsp; [Report a problem](https://github.com/DanielHosseini/Peel/issues)

<img src="docs/images/loading.webp" alt="Peel over the loading screen: ten players as cards with their rank, win rate and how they usually play">

</div>

Peel is mainly for ARAM and ARAM Mayhem, but it works on Summoner’s Rift too. It’s one small program written in Rust, and it doesn’t need Overwolf.

The picture above is the loading screen of a ranked game. The games and players in the pictures are made up.

## Download

After this, Peel updates itself, but never during a champion select or a game.

### Windows 10 or 11

1. Download [`Peel.exe`](https://github.com/DanielHosseini/Peel/releases/latest/download/Peel.exe) and put it in a folder of your own, such as Documents. There’s no installer.
2. Open it. The first time, Windows may say that it doesn’t know the program. Click **More info**, then **Run anyway**.
3. If League is in Fullscreen, Peel shows you how to switch to Borderless.

### macOS 13 or newer

1. Paste this line in Terminal. A download from the browser won’t open, because Peel isn’t registered with Apple.

   ```
   curl -fsSL https://github.com/DanielHosseini/Peel/releases/latest/download/install-mac.sh | bash
   ```

2. Click “Peel can’t see your game” at the top of the window, then **Allow**, and turn on Peel in the list for screen recording. Without it you get no augment letters, countdowns on the minimap or ward reminder. The pictures never leave your Mac.
3. Set League’s Window Mode to Borderless.

Nobody has tried Peel on a real Mac yet. If you do, please [say how it went](https://github.com/DanielHosseini/Peel/issues).

## What it does

### Champion select

<img src="docs/images/champion-select.webp" alt="Champion select in Peel, with both teams, combos, a tip against the lane opponent, runes, spells and four builds to choose from">

Peel suggests bans for your lane and your team, then picks and counters. When you have a champion, it puts up to three rune pages, your summoner spells and up to four item pages in League. The build that fits best goes first in the shop. If you’d rather go crit, lethality or AP, click that one and it goes first instead. If you change something yourself, Peel leaves it alone. To get Peel’s runes or spells back, click them in the app.

### ARAM and Mayhem

<img src="docs/images/aram.webp" alt="ARAM champion select: Teemo is worth the swap">

Peel ranks your cards and the bench, marks one as the best pick and tells you why. Click a champion in Peel, and League picks it or swaps to it.

### During the game

<table>
<tr>
<td width="50%"><img src="docs/images/overlay-augments.webp" alt="Letters on three Mayhem augments"><br>Every Mayhem augment gets a letter from S to D for the champion you’re playing. A question mark means Peel is guessing.</td>
<td width="50%"><img src="docs/images/overlay-objectives.webp" alt="Baron in 12 seconds"><br>Peel reminds you before dragons, Void Grubs, Rift Herald and Baron spawn.</td>
</tr>
<tr>
<td><img src="docs/images/overlay-dead.webp" alt="An item to buy with the reason, and item gold per lane"><br>Peel tells you which boots to buy and which items help against these enemies, and why. While you’re dead, you also see who’s ahead in item gold.</td>
<td><img src="docs/images/overlay-relics.webp" alt="Countdowns on health relics on the minimap"><br>ARAM’s health relics and destroyed inhibitors get a countdown on the minimap. Inhibitors get one on Summoner’s Rift too.</td>
</tr>
<tr>
<td><img src="docs/images/overlay-benchmark.webp" alt="1.2k ahead against Darius"><br>You see how you’re doing against your lane opponent. In ARAM, it’s against the average enemy.</td>
<td><img src="docs/images/overlay-trinket.webp" alt="Ward ready"><br>Peel tells you when your ward is ready, and which ability to level next.</td>
</tr>
</table>

You can turn off each part in Settings. There you can also turn on League’s own timers for all jungle camps on the minimap. `Ctrl + Shift + X` hides the whole overlay and brings it back, and Space hides the loading screen cards.

On Windows, League has to be in Borderless or Windowed for this. In Fullscreen, Peel opens on your second screen instead.

### Champion pages

<img src="docs/images/matchups.webp" alt="Ahri’s page, with every opponent on one line from hard to easy">

Every champion has a page with builds, matchups, ability clips, combos on video, win rates over ten patches and what the pros buy. The numbers in the picture are the real ones from patch 26.24.

There are also tier lists for ranked, ARAM and ARAM Mayhem, and Riot’s patch notes.

### After the game

<img src="docs/images/report.webp" alt="The gold lead of a game by minute, and a map with kills and deaths">

You get the gold lead by minute, a map of where people died, what went well and what to work on. You can open your older games too. If you play on more than one account, Peel keeps the games of each, and you switch between them at the top of the window.

## What Peel never does

- **Hack the game.** Riot’s terms forbid hacks, cheats and bots, so Peel injects nothing into League and never reads or changes its memory. It uses what League shares with other programs, and the picture on your screen.
- **Play for you.** Peel never presses a key or clicks anything in the game.
- **Take your data.** Your saved games, with the names of everyone in them, and your settings stay on your own computer. We don’t collect or store any of it. Peel doesn’t send anyone’s name anywhere. There’s no account, and no ads or tracking.

On Windows, everything Peel saves is in `%APPDATA%\gg.peelapp\peel.db`.

## Where the numbers come from

| What | From |
|---|---|
| Win rates, counters, runes, builds, augment letters | [OP.GG](https://op.gg). The Mayhem win rates are from [arammayhem.com](https://arammayhem.com) |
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

## Legal

The code is under the [MIT licence](LICENSE). You can use, change and share it, as long as you keep the copyright notice. That doesn’t cover what belongs to others, such as Riot’s pictures and game data, or the numbers from the sites above.

Peel isn’t endorsed by Riot Games and doesn’t reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
