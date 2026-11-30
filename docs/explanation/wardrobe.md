# Outfits and the wardrobe requests

A ped's outfit changes through a request: a slot in the game's request table (`0x78a34d4`: count, then
0x80-byte entries; +0x78 generation, +0x7b filled, +0x7c loaded, +0x7d submitted, +0x7e finished). A request
id is `generation << 16 | index`.

## The life of a request

1. **Allocate** (`0x1ad8d40`, out id, out flag, kind). Kind 2 is the player's wardrobe, kind 6 what scripts
   get from the create native.
2. **Fill** from a ped with one of the fill natives, given the ped's script handle and the request:
   `0x3e83710` copies everything the ped wears (38 items for the player in the test), `0x3e835f0` copies
   the ped without its clothes (34 items: body, hair, face).
3. **Submit** (`0x27993d0`, request, 1, two functors). The game streams what the request needs, then marks it
   loaded and submitted.
4. **Apply** (`0x27782f0`, ped, request, two functors). The ped wears the request. Right after loading it can
   refuse; Mangrove retries for up to 5 s.
5. **Finish** (`0x27724c0`, request) closes it, so the ped accepts the next one.
6. **Release** (native `0x3e8ee50`) frees the slot.

The game passes completion functors to submit and apply: 32 bytes each, `{state pointer, invoke, copy,
destroy}`. Mangrove passes functors whose invoke and destroy are an empty function (`0x4380`) and whose copy
copies 4 bytes (`0x13b41f0`), and drives the steps itself.

## Clothes off and on

Clothes off fills one request with everything the player wears and keeps it, fills a second without the
clothes, then submits, applies and finishes the second. Clothes on submits, applies and finishes the kept
one. The steps are called directly, not from a code cave.

## Other peds

The fill natives take a ped's script handle. Mangrove finds handles in the game's handle registry, a swiss
table (group count at `0x7445e40`, groups at `[0x7445e48]`, 0x190 bytes each: 16 control bytes, then 16
slots `{key, id, wrapper}`; the entity is at wrapper +0x18). A ped is an entity with the player's vtable.
Apply takes the ped's entity, the fill natives its handle.

## Mandy replaces Lucia

The model registry maps a model id to an index (`value & 0x3fffff`). Lucia is `0x6b13b6b43f959856`, Mandy
`0x95460bfdb3907738`. The swap maps Lucia's id to Mandy's index and writes Lucia's id into Mandy's model object
(+0x60), so a ped made with Lucia's id gets Mandy's archetype. It takes effect when the character's ped is made
again: a save load or a character switch.
