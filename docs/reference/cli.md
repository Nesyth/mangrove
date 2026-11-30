# Command line

`mangrove.exe` with a first argument that starts with `--` runs one check and exits. It sends the arguments
to the Mangrove running in the game through `\\.\pipe\mangrove-<pid>`; the command runs there, its lines go
to the game's `mangrove.log` and are printed. With no game it runs locally and does not open other processes,
so only commands that need no game do anything.

Commands marked *(research build)* exist only in a build made with `--features research`.

| Command | Does |
|---|---|
| (none) | prints where the player is, or that no game runs Mangrove |
| `--inject` | waits up to 10 minutes for the game and loads `mangrove_dll.dll` into it with a remote thread (only when the loader cannot be used) |
| `--external` | the menu in its own process, reading the game from outside |
| `--preview <out.png> [tab] [sub]` | draws the menu panel to a PNG, without a game |
| `--clone-me` | makes a copy of the player's ped next to the player |
| `--spawn-model <model hex>` | makes a person or animal of that model from the character table next to the nearest vehicle |
| `--mandy-outfit [outfit \| <piece hex>,...]` | puts Mandy's default outfit and base pieces (or the given pieces) on the player |
| `--ped-outfit [<piece hex>,...] [flags]` | puts the given set pieces on the player through a ped-outfit request |
| `--wardrobe` | how many of the player's set pieces are loaded, and how many outfits are in memory |
| `--toggle <name> <0\|1>` | sets one of the on/off settings kept in `settings.txt` (for example `god_mode`) and saves it |
| `--press <key> ... [ms]` | holds keys for the game for that long (default 150 ms), through the game's own key reads; nothing else gets them |
| `--menu [open \| close \| <key> ...]` | opens or closes the menu, or queues menu keys (`up`, `down`, `enter`, `back`, `left`, `right`, `f4`, a letter) |
| `--menu-shot [file.png]` | draws the overlay as it is now into a PNG (default `menu-shot.png` next to the log) |
| `--counts` | how many peds and vehicles are in their pools *(research build)* |
| `--native-loop <0x14... native> <arg hex> [seconds]` | calls a one-argument native over and over for that long *(research build)* |
| `--ped-health` | the nearest eight peds with their health state *(research build)* |
| `--ped-hold [seconds] [distance] [up]` | holds the nearest ped in front of the camera for that long *(research build)* |
| `--ped-kill [index]` | kills the ped at that index of the nearby list *(research build)* |
| `--poke32 <address> <value>` | writes one 32-bit value into the game's memory and prints the old one *(research build)* |
| `--wanted-dump` | the player's wanted component words *(research build)* |
| `--watch-classes [seconds]` | the natives whose arguments look like class ids, with counts *(research build)* |
| `--where` | the player's position and whether in a vehicle |
| `--tp <x> <y> <z>` | the menu's teleport |
| `--tp-raw <x> <y> <z>` | moves the player's body by writing its position, without the game's teleport |
| `--up <metres>` | the player up by that many metres |
| `--waypoint [go]` | the map destination; `go` teleports there |
| `--vehicles` | the vehicle pool near the player: distance, model, position |
| `--spawn <name words>` | the vehicle row for the first model whose name has the words |
| `--spawn-index <i> [ground]` | the vehicle row for model `i` of the catalog (0-based); `ground` leaves an aircraft on the ground |
| `--native <0x14... native> [me \| veh \| f:<float> \| hex ...]` | calls a native through the hook; `me` is the player's handle, `veh` the current vehicle's, `f:` a float in its slot *(research build)* |
| `--repair` | repairs the current vehicle |
| `--pad <step> [/ <step> ...]` | a virtual pad for the game, also in the background; a step is buttons (A B X Y LB RB START BACK LS RS UP DOWN LEFT RIGHT), LT / RT [=0..1], LX / LY / RX / RY [=-1..1] and its ms (default 500); steps follow each other without a gap; an idle pad is first held neutral 1.3 s so the game sees it connected |
| `--super-jump` | boosts a jump that is under way, as the SUPER JUMP toggle does; the player must be moving (the game only feeds the boost while its physics runs) |
| `--ammo-stacks` | the player's ammo stacks by type and count |
| `--watch-access <address> <1\|2\|4\|8> <seconds>` | a data watchpoint (debug registers on all game threads, up to 60 s): lists the code that read or wrote the address, as 0x14... addresses; length 0 watches execution and lists rcx, rdx, rsi and rdi after the address, 11, 12, 14 or 18 (hex) watches writes only, 21, 22, 24 or 28 writes that leave the first byte non-zero *(research build)* |
| `--watch-log <address> <seconds>` | logs every write to a 4-byte address (up to 30 s): time, the writing code, the 16 bytes around it as floats and the first three callers, into watch-log-<address>.tsv next to the log *(research build)* |
| `--paint primary\|secondary\|finish <n>` | paints the current vehicle with colour n (numbers as in VEHICLES › CUSTOMIZE, from 1) |
| `--time <hour>` | sets the clock to that hour (the clock goes forward to it), as WORLD › TIME OF DAY does |
| `--car-item <kind hex> <n>` | puts the n-th item (from 1) of an item kind on the current vehicle; with too large an n, prints how many the kind has |
| `--ped-scan <list file> <start> [<value hex> \| ptr]` | in the background, calls each native of the list on the nearest person (spawned when none) and appends to `ped-scan.tsv`: gone, health state change, distance moved, record bytes changed; `ptr` passes a pointer to the handle; `stop` ends a scan *(research build)* |
| `--ped-test <native> [<value hex> \| ptr]` | brings the nearest person in front of the camera, calls one native on it and reports it at 0.3, 1 and 2.5 s *(research build)* |
| `--ped-states` | peds within 40 m with their entity, health state byte and its address *(research build)* |
| `--boost <km/h>` | sets the current vehicle's speed along its heading (0 stops it) |
| `--give <weapon words>` | the weapon row |
| `--item <index>` | the item row (0 health, 1 adrenaline, 2 parachute) |
| `--ammo <rounds>` | fills every known ammo type to that count |
| `--add-cash <n>` | adds to the bank |
| `--wanted <0..6>` | sets the wanted level |
| `--god-test <metres> [off]` | god mode on (or off), a fall from that height, the health block logged for 8 s |
| `--selftest ammo\|ammolist\|wanted\|jump` | runs one toggle loop against the game *(research build)* |
| `--sight` | the player's and the camera's positions, the camera's forward vector, and the ped nearest the line of sight (120 m) *(research build)* |
| `--stream <model hex>` | asks the game for a model, waits up to 20 s for it, releases the request; logs how long it took |
| `--scripts [raw]` | the script registry: id and state, `raw` adds the first 0x60 bytes of each entry *(research build)* |
| `--threads [seconds]` | native calls per OS thread for that long (default 5): calls, plain-native calls, `SET_ENTITY_COORDS` calls and the scripts seen, with the owner script *(research build)* |
| `--record <seconds> [tag]` | records every native call for that long into `watch-<tag>-<time>.tsv` (script, native, argc, count, up to 8 argument samples); compare with `python tools/watch_diff.py` *(research build)* |
| `--watch <seconds> [va...]` | logs native calls for that long; with addresses, each call of those natives with its arguments, else the 60 most called *(research build)* |
| `--models` | Lucia's and Mandy's registry slots, model objects, ids, and which one the player wears |
| `--model-swap [off]` | Mandy replaces Lucia in the registry, or the swap undone |
| `--clothes [off\|cycle]` | clothes off; `cycle` puts them back on after 8 s |
| `--peds [metres]` | peds within that radius (30 m): distance, model, script handle |
| `--ped [info\|bring]` | the nearest ped's model and distance; `bring` puts it 2.5 m in front of the player |
| `--ped-clothes [cycle]` | the nearest ped's clothes off (or back on in the same process); `cycle` puts them back after 8 s |
| `--wear <request>` | submits (if needed), applies and finishes a wardrobe request on the player |
| `--finish <request>` | finishes a wardrobe request |
| `--become <NAME>` | play as a story character: LUCIA / JASON switch to their own ped, others (MANDY, BRIAN, ...) are made next to the nearest vehicle; the new ped stands where the player stood |
| `--become-model <model>` | play as any model the character table lists (hex model id) |
| `--become-ped <i>` | take over the i-th ped within 80 m (nearest first) |
| `--become-kind <KIND>` | take over the nearest live ped of a kind (DOG, BIRD, ...) within 2 km |
| `--back` | back to the ped played before the first switch (same process only; the menu keeps it for the session) |
| `--makeable [KIND]` | how many models the character table can make, per kind, and the first ones of a kind |
| `--ped-models [n\|all]` | ped models in the registry with their kind hash; `all` writes `ped_models.txt` |
| `--char-in-vehicle <NAME> [seat]` | makes a character in the player's vehicle (seat 0 = first passenger, -1 = driver, -2 = beside) |
| `--wardrobes` | other models whose sets have loaded pieces (label, model, piece count) |
| `--char-outfit <model> <key,...>` | puts set pieces of that model on the player (character-outfit request) |
| `--restore-look` | puts the player's own base pieces (face, hair, body) back |
| `--enter-nearest` | puts the player in the driver seat of the nearest vehicle within 40 m |
| `--call <rva> [args]` | a plain call of a title function (hex) *(research build)* |

`--call` and `--native` run title code with whatever arguments are given. Check every pointer argument
first: a null or stale pointer ends the game session.
