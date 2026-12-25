# Piles

Heaps of loose pieces, designed in the Curio Editor and built by a game from a seed: rubble, boulders, bones, planks,
scrap, coins (f-fu8s). A `.pile` file says what the pieces are, how they heap up, and how size and mix change from the
middle to the edge. One file builds as many different piles as there are seeds, and the same file, seed and surroundings
always build the same pile.

The engine offers shapes, not subjects: a bone pile is only an example design made of rods and stones.

| Package | What it owns |
| --- | --- |
| `optional_systems/piles_core` | The `.pile` format, checking it, settling pieces, meshes and pictures. No engine or GPU. |
| `optional_systems/piles` | The `Pile` facet, the `PileAsset`, the material and the detail levels. |
| `optional_systems/piles_editor` | The editor plugin: the designer, and `Pile` facets drawn in compositions. |

Curves, varying numbers, colours, pictures, seeded choices and walls are in `optional_systems/design_core`, shared with
[plants](plants.md) and [covers](covers.md). A game that does not link `piles` pays nothing for it.

## Making a pile, start to finish

1.  **Start a file.** In the Asset tab, right-click a folder (or use the + button) and pick **New Pile**, then a starting
    point: Empty, Boulder, Rockfall, Fallen wall, Bone pile, Skeleton, Planks, Coins or Scrap. Each is an ordinary
    `.pile` file. Choosing a `.pile` file opens the designer: the pieces on the left, the 3D view in the middle, steps,
    seeds and readouts below, the inspector on the right.
2.  **Add the big pieces.** Click **+ Add piece** and pick a shape: `stone`, `block`, `rod`, `disc`, `parts` or `model`.
    Set its `count` and `size` in the inspector. The view follows every slider as it is dragged, before the file is saved;
    a slow pile shows a reduced one until the slider is let go. A field changed from its default is marked, and its ↺
    button puts the default back. Hover a field for what it does and its units.
3.  **Shape the heap.** Click **HEAP**. Its outline and profile are drawn over the view: drag the squares for its width,
    length and height, and the dots for its profile. `outline` is `round`, `ragged`, `ring`, `row`, or `drawn`, whose
    dots go round its edge. `core` puts a plain mound inside, so a tall pile needs fewer pieces.
4.  **Make it smaller toward the edge.** Open *middle to edge* under `size` and drag the curve. The same curve under
    `count` moves more of the pieces to where it is high, so two kinds can change places from the middle to the edge.
    Without a curve both are even.
5.  **Fill the gaps.** Add smaller pieces below the big ones in the list: pieces are put down from the top of the list to
    the bottom. `to` above 1 spills them round the foot. Drag a row to move it; right-click it to rename, duplicate, copy,
    paste, show alone or delete it; untick it to switch it off.
6.  **Say how they lie.** Under *How it lies*, `rest` is `tumbled`, `flat`, `upright`, `leaning` or `stacked`; `tilt` is
    how far they stray from it, `sink` how deep they sit, and `overlap` how far they may press into others.
7.  **See what did not fit.** A row marked with **!** lost pieces: hover it, or read the readouts, for why. Usually the heap
    is too low or too narrow for that many. The view **What holds what** marks pieces that touch very little in red; click
    a piece to see only what holds it.
8.  **Step through it.** **Step** builds the pile one piece at a time, in the order they were put down.
9.  **Colour it.** **COLOURS** holds the pile's colours; a piece that sets its own takes those instead. `under_dark` and
    `edges` do most to make pieces stand apart. `cover` is moss, snow or dust on one side, and `ground_colour` fades the
    foot into the floor.
10. **Judge it by its worst pile.** The seeds strip shows several side by side; click one to look at it, and star the good
    ones to put them in `seeds`. **On** tries it on a slope, against a wall or in a corner.
11. **Check it as the game sees it.** Tick **Game look** and **Distance**. The readouts give each level's triangles and
    pieces, the time to build and the true size; over `max_triangles` they say which piece costs the most.
12. Save. Undo, redo and unsaved changes are the editor's own; dragging a slider or a handle is one step of undo.

Clicking a piece in the view chooses its row, and its kind is lit up. F frames the pile. Delete, Ctrl+D, Ctrl+C and Ctrl+V
delete, duplicate, copy and paste what is chosen, also into another file.

### Things made of parts

A `parts` piece is made of simple shapes: a skull, a wheel, a broken chair. Click **›** on its row (or **Open its parts**)
to see it on its own. Each part has a middle (`at`), a `turn` and a `size`, in shares of the whole thing's size, so the
piece's own `size` makes all of it larger. Drag the coloured squares to move the chosen part, the dots to turn it, and the
pale square to size it. `mirror` makes a second one on the other side; `repeat` makes a row of them, each `repeat_step`
further, turned by `repeat_turn`, and sized along `repeat_size`. A rib cage is one bent rod, mirrored across and
repeated six times: see the Skeleton starting point.

### Your own models

A `model` piece picks from your `.glb` files by weight: **+ model** lists those in the project's assets. They become part
of the pile's one mesh, with each material's base colour picture made at most 64 pixels a side. A picture that repeats
over a model is taken from its first copy.

## How a number works

A plain number, or `{ value: 0.6, vary: 0.25, out: [[0, 1], [1, 0.6]] }`. `vary` is how far it strays at random, as a share
of the value, for angles too: `{ value: 10, vary: 1 }` is from 0 to 20 degrees. `out` is a curve that multiplies it, from
the pile's middle (0) to its edge (1). In a `ring` or a `row` the middle is the line of its crest. A field left out takes
its default. Every length is in metres before the pile's `scale`.

```yaml
format: 1
name: Fallen wall
heap: { width: 2.4, height: 0.9, outline: round, profile: [[0, 1], [0.5, 0.6], [1, 0]] }
pieces:
  - id: blocks
    shape: block
    count: { value: 7, vary: 0.3 }
    size: { value: 0.6, vary: 0.25, out: [[0, 1], [1, 0.6]] }
    rest: tumbled
    colours: [["4c4858", "8c8494"]]
  - id: chips
    shape: stone
    count: 24
    size: { value: 0.16, vary: 0.4, out: [[0, 1], [1, 0.4]] }
    to: 1.5
    bunch: 0.4
```

A piece's `id` is fixed: its random choices are drawn from it, so changing one piece leaves the choices of the others as
they were (they may still come to rest elsewhere, on or beside the changed one). Renaming in the editor sets `name` and
leaves the `id`. `reseed` reshuffles one piece alone.

`levels` is a list of detail levels: `from` (metres from the camera), `keep` (share of the pieces: the smallest go first,
except those the outline would shrink without), `detail` (how finely shapes are cut, as a share of the full pile's) and
`casts_shadows`. Left out, there are three.

## How pieces settle

By rules, not physics, so it is quick and always the same. Pieces go down one at a time in list order. Each is turned as
`rest` says, tipped to what is under it, and lowered until it touches. If it is not held on all sides it presses in as far
as `overlap` allows, and if that is not enough it moves off what it touches, outward and down. If it would rise above the
heap's height, or leave its room, another place is tried; after twelve it is left out and counted in `Built::left_out`.

## Using it in a game

Put a `Pile` facet beside a `Transform3D`:

| Field | What it does |
| --- | --- |
| `pile` | The `.pile` asset |
| `seed` | Which pile; 0 picks one from where it first stands in the world, and keeps it when it moves |
| `approved_only` | Seeds count through the designer's `seeds` only |
| `scale` | In place of the pile's own; empty keeps it |
| `tint` | A colour it leans to, as far as its alpha says |
| `cast_shadows` | On or off |

The `piles::habit::draw_piles` habit builds each pile once (again only when a field it is built by changes) and draws the
detail level its distance from the camera calls for, as one draw. Or take the plain data:

```rust
let asset: Arc<PileAsset> = Assets::load_asset(&uid);
let built = asset.build(&PileOptions::seed(7));
// built.levels[i].mesh: positions, normals, uvs, and the piece and part of each corner; built.picture: its RGBA picture
// built.width(), height(), low, high; built.left_out; built.fixes
for piece in &built.placed {
    // piece.id, position, axes, size, model, what it holds on to
}
let model = PileModel::new(built); // or this, for engine meshes and a material ready to draw
```

**Many piles in one draw.** A `PileGroup` builds them into one mesh and one picture:

```rust
let mut group = PileGroup::default(); // a 512 by 512 picture; set `palette` for another size
for spot in spots {
    asset.add_to(&mut group, &PileOptions::seed(spot.seed), spot.position, spot.degrees);
}
let ground = PileModel::new(group.finish());
```

Any mix of designs can go in one group. `PileGroup::add` takes a `PileFile` where there is no asset, and `build_with` builds
one pile on a `Palette` of the game's own, for merging meshes another way (`PileMesh::merge`). A merged level takes over at
the furthest `from` of its piles.

**Where it lies.** `PileOptions::surroundings`, in the pile's own space with its middle at the origin:

| Field | What it does |
| --- | --- |
| `bounds` | A box no piece leaves. What sinks into its floor is cut off there |
| `walls` | `Surface`s, their fronts toward the pile. Pieces stay in front of them, and `leaning` ones lean on them |
| `avoid` | Boxes and balls pieces keep clear of |
| `ground_height`, `ground_slope` | The ground's height at the middle, and its rise per metre along x and z |

`Surface` and `Obstacle` are the same types plants take.

## Gotchas

*   A broken or out of range file never panics: it falls back and says what it changed (`PileAsset::fixes`,
    `Built::fixes`, and the designer's *things were put right*).
*   The editor rewrites the file, so YAML comments are lost; keep notes in `note`.
*   Pieces never go under others: each comes down from above. Put big ones first in the list.
*   `size` is a made shape's longest side. A `parts` piece can reach past it, where its parts do.
*   In a composition, a facet's fields start from zero, as every facet's do: set `cast_shadows: true` there.
*   A `.glb` named by a `model` piece must be in the asset manifest. A plain block stands in for one that cannot be read.
*   A pile is a picture and a mesh, not physics: use `Built::placed` for collision.

## Every field

<!-- fields: made by piles_core::reference(); `cargo run --release -p piles_core_tests --example reference` prints it -->
#### Pile

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `format` | whole number | 1 | 1 to 1 | - | the pile | File format version, so old piles can be upgraded |
| `name` | text | empty |  | - | the pile | Shown in the editor; the file name when empty |
| `note` | text | empty |  | - | the pile | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `scale` | varies | 1, vary 0.15 | 0.01 to 100 | × | the pile | Size of the whole pile |
| `seeds` | whole numbers | [1.0, 2.0, 3.0, 4.0] | 0 to 1000000000 | - | the pile | Seeds the designer approved. A game can use only these, or any seed |
| `max_triangles` | whole number | 3000 | 10 to 1000000 | triangles | the pile | Budget for the full detail pile. The editor warns above it |

#### Heap

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `heap.width` | number | 2 | 0.05 to 50 | m | the pile | How wide it is |
| `heap.long` | number | 1 | 1 to 10 | × | the pile | Its length as a multiple of its width |
| `heap.height` | number | 0.6 | 0 to 20 | m | the pile | How high pieces may heap on each other. 0 is one flat layer |
| `heap.outline` | choice or curve | `round` | `round`, `ragged`, `ring`, `row`, or a curve from 0 to 2 | - | the pile | Its edge seen from above: `round`, `ragged`, `ring` (open in the middle), `row` (a straight bank), or a curve of the radius once round. In a ring or a row the middle is the line of its crest |
| `heap.profile` | curve | [[0.0, 1.0], [1.0, 0.0]] | 0 to 1 | share | the pile | Its height from the middle to the edge |
| `heap.core` | true or false | false |  | - | the pile | A plain mound inside, so a tall pile needs fewer pieces |

#### How many, where

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `count` | varies, curve | 8 | 0 to 500 | - | all pieces | How many. The curve says where more of them go, and leaves the number as it is |
| `from` | number | 0 | 0 to 3 | share | all pieces | Nearest the middle they lie, as a share of the pile |
| `to` | number | 1 | 0 to 3 | share | all pieces | Furthest from the middle they lie. Above 1 is spill round its foot |
| `bunch` | number | 0 | -1 to 1 | - | all pieces | 0 is even, 1 mostly toward the middle, -1 toward the edge |
| `chance` | number | 1 | 0 to 1 | share | all pieces | Chance that a pile has any of this piece |
| `reseed` | whole number | 0 | 0 to 1000000 | - | all pieces | Reshuffles this piece alone |

#### Place

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `at` | numbers | [0.0, 0.0, 0.0] | -4 to 4 | share | all parts | Its middle, along, up and across, in shares of the whole thing's size |
| `turn` | numbers | [0.0, 0.0, 0.0] | -360 to 360 | ° | all parts | Its turn round its length, round the upright, then round the line across |
| `size` | varies | 0.5 | 0.01 to 4 | share | all parts | Its longest side, as a share of the whole thing's size |
| `mirror` | choice | `none` | `none`, `along`, `up`, `across` | - | all parts | A second one on the other side of the middle |
| `repeat` | whole number | 1 | 1 to 24 | - | all parts | How many there are in a line |
| `repeat_step` | numbers | [0.1, 0.0, 0.0] | -4 to 4 | share | all parts | From each one to the next, in shares of the whole thing's size |
| `repeat_turn` | numbers | [0.0, 0.0, 0.0] | -360 to 360 | ° | all parts | Turn added from each one to the next |
| `repeat_size` | curve | flat | 0 to 2 | × | all parts | Their size from the first to the last |

#### Shape

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `size` | varies, curve | 0.3 | 0.005 to 20 | m | all pieces | Its longest side |
| `tall` | varies, curve | 0.7 | 0.01 to 4 | share | stone pieces; stone parts | Its height as a share of its size |
| `wide` | varies, curve | 0.85 | 0.01 to 4 | share | stone pieces; stone parts | Its width as a share of its size |
| `tall` | varies, curve | 0.55 | 0.01 to 4 | share | block pieces; block parts | Its height as a share of its size |
| `wide` | varies, curve | 0.65 | 0.01 to 4 | share | block pieces; block parts | Its width as a share of its size |
| `tall` | varies, curve | 0.15 | 0.005 to 4 | share | rod pieces; rod parts | Its thickness up and down as a share of its size, before `flat` |
| `wide` | varies, curve | 0.15 | 0.005 to 4 | share | rod pieces; rod parts | Its thickness across as a share of its size |
| `tall` | varies, curve | 1 | 0.01 to 4 | × | disc, parts, model pieces; disc parts | Its height as a multiple of its own |
| `wide` | varies, curve | 1 | 0.01 to 4 | × | disc, parts, model pieces; disc parts | Its width as a multiple of its own |
| `rough` | varies, curve | 0.4 | 0 to 1 | - | stone pieces; stone parts | How lumpy it is |
| `detail` | whole number | 1 | 0 to 3 | - | stone pieces; stone parts | How finely it is cut. Each step costs four times the triangles |
| `cuts` | whole number | 2 | 0 to 12 | - | stone pieces; stone parts | Flat faces, for a split rock |
| `wear` | varies, curve | 0.3 | 0 to 1 | - | block pieces; block parts | How worn its corners are |
| `flat` | varies, curve | 1 | 0.02 to 1 | - | rod pieces; rod parts | 1 is round, less is a flat board |
| `bend` | varies, curve | 0 | -300 to 300 | ° | rod pieces; rod parts | How far it curves from end to end. Above 0 its ends rise |
| `ends` | varies, curve | 0 | 0 to 3 | - | rod pieces; rod parts | How far its ends swell |
| `broken` | varies, curve | 0 | 0 to 1 | share | block, rod pieces; block, rod parts | Chance that an end is snapped off |
| `thick` | varies, curve | 0.12 | 0.005 to 2 | share | disc pieces; disc parts | Its thickness as a share of its size |
| `dish` | varies, curve | 0 | 0 to 1 | share | disc pieces; disc parts | How far its rim stands over its middle, as a share of its size |
| `models` | paths and weights | none | 0 to 100 | - | model pieces | Your `.glb` files, each with how often it is picked |
| `flat_shaded` | true or false | true |  | - | all pieces; all parts | Hard facets for a low poly look |

#### How it lies

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `rest` | choice | `tumbled` | `tumbled`, `flat`, `upright`, `leaning`, `stacked` | - | all pieces | `tumbled` (any way up), `flat` (on its broadest side), `upright`, `leaning` (against the pile or a wall) or `stacked` (square on what is below) |
| `tilt` | varies, curve | 10, vary 1 | 0 to 90 | ° | all pieces | How far it strays from that |
| `face` | choice | `any` | `any`, `out`, `around`, `along` | - | all pieces | Which way its long side points: `any`, `out` from the middle, `around` it, or `along` the pile |
| `sink` | varies, curve | 0.1 | 0 to 1 | share | all pieces | Share of it buried in what is below |
| `overlap` | number | 0.15 | 0 to 1 | share | all pieces | How far it may press further into others to lie steady |

#### Colours

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `colours` | colour pairs | `5c5a58` to `9a9690` |  | - | the pile | Pairs from foot to top. Each piece picks one |
| `vary` | number | 0.1 | 0 to 1 | share | the pile | How far each piece's shade strays |
| `edges` | number | 0.2 | 0 to 1 | share | the pile | How much paler worn edges are |
| `under_dark` | number | 0.4 | 0 to 1 | share | the pile | How dark it gets deep between pieces |
| `cover` | number | 0 | 0 to 1 | share | the pile | How much of it a coating covers: moss, snow, dust |
| `cover_colours` | colour pair | `3c5a28` to `6a8a3c` |  | - | the pile | The coating's colours |
| `cover_side` | choice | `up` | `up`, `north`, `south`, `east`, `west` | - | the pile | The side the coating is on; north is -z |
| `ground_colour` | colour or none | none |  | - | the pile | Colour its foot fades into |
| `ground_blend` | number | 0.2 | 0 to 10 | m | the pile | Over what height its foot fades |
| `tint` | colour or none | none |  | - | the pile | A colour the game leans it to |
| `tint_amount` | number | 0 | 0 to 1 | share | the pile | How far it leans to `tint` |
| `colours` | colour pairs | `5c5a58` to `9a9690` |  | - | all pieces; all parts | Left out, the pile's own |
| `vary` | number | 0.1 | 0 to 1 | share | all pieces | Left out, the pile's own |
| `edges` | number | 0.2 | 0 to 1 | share | all pieces; all parts | Left out, the pile's own |
| `cover` | number | 0 | 0 to 1 | share | all pieces; all parts | Left out, the pile's own |
| `cover_colours` | colour pair | `3c5a28` to `6a8a3c` |  | - | all pieces; all parts | Left out, the pile's own |
| `cover_side` | choice | `up` | `up`, `north`, `south`, `east`, `west` | - | all pieces; all parts | Left out, the pile's own |

<!-- end of fields -->
