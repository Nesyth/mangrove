# Mangrove documentation

| Kind | For | Pages |
|---|---|---|
| Architecture | the whole system at a glance | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Tutorials | a first session, step by step | [first-session](tutorials/first-session.md) |
| How-to guides | one task each | [build and deploy](howto/build-and-deploy.md), [add a menu row](howto/add-a-menu-row.md), [call a title function](howto/call-a-title-function.md), [check with the CLI](howto/check-with-the-cli.md) |
| Reference | exact facts to look up | [CLI](reference/cli.md), [keys and pad](reference/keys-and-pad.md), [hook protocol](reference/hook-protocol.md), [addresses](reference/addresses.md) |
| Explanation | why things work the way they do | [the script hook](explanation/script-hook.md), [model streaming and spawning](explanation/model-streaming.md), [outfits and the wardrobe requests](explanation/wardrobe.md), [characters and the player switch](explanation/characters.md), [how Mangrove gets into the game](explanation/loading.md), [vehicle items and paint](explanation/vehicle-items.md), [velocity and physics](explanation/physics.md) |
| Technical debt | what is known to need work | [TECH-DEBT.md](TECH-DEBT.md) |

Rules for these docs:

- One page, one kind. A how-to guide does not explain; it links to the explanation.
- Reference pages state facts only and are kept in step with the code in the same change.
- A decision that changes gets a new record that supersedes the old one; old records stay.
- Addresses are written as RVAs against the title image (`0x3de745c`) or as the image-based VA the
  disassembly shows (`0x143de745c` = image base `0x140000000` + RVA).
