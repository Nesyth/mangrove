# Vehicle items and paint

A vehicle's look is a list of items: body parts, wheels and the paint layers. Each item is an entry in one global
catalog of about 52,800 items. The mod shop changes a car by adding and removing items, and Mangrove does the
same.

## The catalog

| Where | What |
|---|---|
| `[0x14ab83eb8]` | the catalog: item count at `+0x14`, an array of 32-bit offsets at `+0x18` |
| `[0x14ab83ec0]` | the base those offsets are added to |
| item `+0x10` | its definition; the kind (the slot the item fills) is at definition `+0xc` |
| item `+0x19` | 1 when a script may add it |
| item `+0x20` | the item hash that natives take |

## Adding an item

Native `0x144a7e390` takes a vehicle handle and an item hash (`game::add_vehicle_item`):

1. `0x144abe000` resolves the handle and takes the vehicle's items component `0x144e68150(id)`. That is column `0x1e`
   of the vehicle table at `0x14abbdfd0`.
2. `0x143d1e490` finds the hash in the catalog.
3. `0x143d1e560` equips the item and removes the item in the same slot.

Native `0x144a8cf40` removes an item.

The items component lists the equipped items: the count is at `+0x304` and the item pointers at `+0x308`. It also
keeps the primary colour as R, G, B, A bytes (linear) at `+0x28`.

## Paint kinds

| Kind | Items | Seen |
|---|---|---|
| `fdb508cb` | 250 | the primary colour of the body |
| `ace68306` | 420 | the secondary colour (stripes, trim) |
| `96853611` / `7f520968` | 250 / 420 | no change seen from behind the car |
| `5a3d8325` / `05271c29` | 250 / 420 | no change seen from behind the car |
| `c22b0bd3` | 90 | the paint finish: one item turned glossy white into grey brushed metal (PAINT FINISH) |
| `1fd596cb` | 89 | no change seen from behind the car |

Factory paint jobs list one item of each of the six 250 / 420 kinds together.

## The palette

`crates/catalog/src/paint.rs` is generated. `tools/paint_palette.py` adds each primary to a throwaway car and reads
`+0x28` back. `tools/gen_paint.py` then converts the colours to sRGB, sorts them by hue, names them, and lists the
secondaries that scripts may add. The secondary colour leaves no RGB in the vehicle's components, so its rows are
numbered.
