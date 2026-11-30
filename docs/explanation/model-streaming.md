# Model streaming and spawning

A vehicle can be created only when its model is resident. The title keeps models in a registry: a hash map
at RVA `0x76d5cd0`, looked up by the function at `0xbf810`. `MODEL_LOADED` (native at `0x44695e0`, body at
`0x1b95e00`) answers whether one is resident.

## The script tracker

`REQUEST_MODEL` (`0x4482280`) does not stream by itself. It registers the request with the running script's
streaming tracker: TLS +`0x1478` gives the script registry entry, and its object +`0x378` holds the tracker.
Only scripts of one class (vtable +`0x58` = image + `0x4870`) have a real tracker. A request made in another
script's window is accepted and never served. That is why spawns failed for models that were not near the
player, and not because memory ran low.

Mangrove lists the registry (capacity at `0x98c1840`, table at `0x98c1848`) and keeps the scripts of that class
with a tracker and a state other than 7 that belong to the script phase; the character request runs in the
first one. Vehicles no longer use `REQUEST_MODEL` or the script's vehicle request (11-30).

## The engine spawn

Every vehicle comes from the engine's own vehicle cheat (`0x3011d30`, given a model id), which streams any
model and spawns the vehicle next to the player. Mangrove posts it as a functor `{model id, ENGINE_SPAWN, ret,
ret}` to the deferred-call queue (`0x2e5b80`, queue 4). On a thread with no queue, it runs at once. The cheat
deletes its previous vehicle, whose id it keeps at `0xaa93230`; Mangrove sets that id's low 17 bits (no
vehicle) before each spawn, so earlier spawns stay.

Inside, the spawn asks for the model (`0x7a0f90`) and checks it is in (`0x51e7ff0`). When it is not, it loads
everything asked for at once (`0x59634c0`), which takes a shared scratch buffer; if another load holds that
buffer the game stops on an assert (DUSTER 11-29 01:02, BUFFALO 06:28). So Mangrove first asks for the model the
same way and waits for it to arrive (`game::stream_model`: model index `0x0bf810`, request with the flags at
`0xaaeb6ec`, poll `0x51e7ff0` every 100 ms for up to 20 s), posts the spawn only then, and releases its request
(`0x52d56f0`) once the vehicle exists. The spawn then finds the model in and never loads at once.
`MANGROVE_SYNC_SPAWN=1` brings back the old path. Characters stream their model the same way before the
character native runs. Planes take the same path (17 aircraft checked 11-30).

## Seating and lifting

After a spawn the vehicle is found in the vehicle pool (RVA `0xabbe7d0`, 700 slots of 256 bytes) as the
nearest new entry of that model. Some slots sit on guarded pages, so the pool is read slot by slot.
`SET_PED_INTO_VEHICLE` seats the player, and an aircraft gets its engine on. A plane is moved 250 m up with
`SET_ENTITY_COORDS` on its handle and given 75 m/s along its heading, held for 3 s once its physics wakes. A
helicopter gets its blades to full speed (native `0x44c37f0`, vehicle handle and 1.0: it checks the vehicle type
byte +`0xfa` = 5 and writes the float to +`0x474` of the helicopter's component `0x214`), is moved 60 m up the
same way, and gets full blades again; without it a lifted helicopter fell at about 16 m/s, because the engine-on
native does not spin the rotor up.
