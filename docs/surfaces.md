# Surfaces

The look of floors and walls (f-8bmw). A `.surface` file says what a surface is laid with, how it has aged and what marks are
on it. The game says what each place is like, so one design looks different in every room. The same file, place and seed
always give the same surface.

The engine offers patterns and effects, not subjects: "crypt floor" is only a design.

| Package | What it owns |
| --- | --- |
| `optional_systems/surfaces_core` | The `.surface` format, checking it, making pictures and meshes, and `at`. No engine or GPU. |
| `optional_systems/surfaces` | The `Surface` facet, the `SurfaceAsset`, and the materials. |
| `optional_systems/surfaces_editor` | The editor plugin: the designer, and `Surface` facets drawn in compositions. |

Colours, curves, noise and seeded choices are in `optional_systems/design_core`; reading pictures and `.glb` files is in
`optional_systems/design_assets`; the ground, its maps and shapes are [placement](placement.md)'s own. A game that does not
link `surfaces` pays nothing for it.

Which one to use: if it stands up, it is a [plant](plants.md), a [pile](piles.md) or a [cover](covers.md). If it is flat, it
is a surface. It paints and does not carve: a crack is a colour, not a groove.

## Making a floor, start to finish

1.  **Start a file.** In the Asset tab pick **New Surface**, then a starting point: Empty, Slabs, Chequered tiles, Cobbles,
    Bricks, Planks, Metal plates, Bare earth, or Ageing only (for a wall that has a mesh of its own).
2.  **Lay it.** Choose **PATTERN** and set its `kind`, `size`, `gap` and `colours`. **BASE** is what shows where pieces are gone.
3.  **Add layers.** **+ Add layer** puts one on top. The list is in the order they lie: drag to reorder, untick to hide,
    right-click to show one alone.
4.  **Say how it treats the pieces.** While the `follows` menu is open, the pieces, joints or edges it means light up.
5.  **Say where.** `needs`, `likes` and `clear` name maps and shapes. **Map** lays any map over the view.
6.  **Age it.** The **Age** slider runs from newly laid to ruin. The strip shows five ages; click one to take it.
7.  **Paint marks.** Drag a picture from the Asset tab onto the view, then drag its handles to move, size and turn it.
8.  **Try it elsewhere.** **Place** has a dry room, one by water, one lit by a lamp, a doorway, and every `.space` of the
    project. **On** shows only a floor, wall or column, or lays the layers over a `.glb` that looks along +z.
9.  **Look for repeats.** **Repeat check** shows a floor 48 metres wide from high up.

A click in the view chooses the topmost layer there, or the pattern, with the piece outlined. F goes back to eye height.
Delete, Ctrl+D, Ctrl+C and Ctrl+V work on the chosen layer. The line under the view says what it costs.

## How a surface is described

```yaml
format: 1
name: Old slabs
age: 0.6                                   # 0 newly laid, 1 a ruin
base: { colours: ["585044", "70665a"] }
pattern:
  kind: slabs
  size: [2.0, 1.15]                        # metres
  gap: 0.09
  colours: ["66767e", "707e84"]            # each piece picks one
layers:                                    # from the bottom up
  - { id: gone,   type: missing, amount: 0.3, size: 6 }
  - { id: cracks, type: crack, amount: 0.22, follows: piece }
  - { id: sign,   type: mark, picture: marks/sun.png, at: shrine, size: 1.2 }
  - { id: moss,   type: growth, amount: 0.5, follows: joints, needs: { damp: [0.3, 1] } }
```

A layer's `id` is fixed: its random choices are drawn from it. Renaming in the editor sets `name` and leaves the `id`.

**What goes with a piece.** Cracks, chips, wear and marks are gone where their piece is missing, whatever the order. A layer
that follows `joints` can grow anywhere a piece is gone.

**Age.** A layer has `amount` times its `with_age` curve. Growing older only adds: a curve that falls is kept at its highest.
Only a `mark` may fade. `age_by` names a map that gives each place its own age, and a game can set one age in the options.

**Names for `needs` and `likes`.** The ground's maps (the file's own `maps`, its `placement`'s, the space's, then traces), and
these, which every wall and column has:

| Name | On a wall | On a floor |
| --- | --- | --- |
| `up` | 0 at the foot, 1 at the top | 0 |
| `foot` | 1 at the foot, 0 at `near` metres up | 1 at a wall or column |
| `top` | 1 at the top | 0 |
| `corner` | 1 at an inside corner | 1 at a wall |
| `faces_up` | How far its own mesh faces up there | 1 |
| `shade` | What the face says | 0 |

A map of the floor is read in front of the wall's foot, so damp by a pond climbs the wall beside it.

## Using it in a game

Put a `Surface` facet beside a `Transform3D`:

| Field | What it does |
| --- | --- |
| `surface` | The `.surface` asset |
| `width`, `depth` | The piece's size in metres. `depth` is a wall's height |
| `upright` | A wall that stands on the form and looks along its +z, not a floor |
| `space`, `walls` | A `.space` to cover instead, and how high the walls round it are |
| `seed`, `approved_only` | Which one. All of one seed run on from each other, so 0 is the same as 1 |
| `aged`, `age` | `aged` takes `age` in place of the file's |
| `texels` | Texels to a metre; 0 takes 16 |
| `over`, `lift` | Only the layers, see-through elsewhere, and how far they stand off |
| `tint`, `cast_shadows` | A colour it leans to, as far as its alpha says; off unless asked for |

Or take the plain data. A `Place` lists floors, faces and columns:

```rust
let place = Place { floors, faces, columns, ..Place::of_space(space, 0.0) };
let surface = asset.lay(&place, &SurfaceOptions { texels: 16.0, ..SurfaceOptions::seed(7) });
for sheet in surface.make_all().sheets { /* sheet.picture, sheet.vertices, sheet.indices */ }
```

`make` takes some of the parts; they are the same as in the whole. `Face::round_space` finds the walls round open ground. A
face's `ends` say what it meets, so pieces go round corners.

**Over a mesh.** Set `over`, `lift` and `own` (the mesh's own colour, which layers fade into), and give each face a `Skin`: the
front of its mesh, and the outlines of its bricks if `follows` should go by them.

### What others can ask

```rust
let here = surface.at([x, y, z]); // colour, base, piece, broken, height, and how much of each layer
surface.leave_in(&mut placed);    // `paved`, `broken` and every layer's `leaves`, as traces
surface.add_to(&mut space);       // the same as maps of the space
```

A cover takes the colour of its feet from the surface under it. Give its layers `ground_blend`, and no colour of the ground:

```rust
let ask = surface.clone(); // an Arc
let ground = Ground { colour: Some(GroundColour::new(move |at| ask.floor_at(at).colour)), ..Ground::new(space) };
```

`Place::stains` (spots with a colour and a reach) and `stain_sheets` (a cover's own stain) colour the surface under what
stands on it. They lie over the last `missing` layer and under the layers above it.

## Gotchas

*   A broken or out of range file never panics: it falls back and says what it changed (`SurfaceAsset::fixes`, `Surface::fixes`).
*   The editor rewrites the file, so YAML comments are lost; keep notes in `note`.
*   Pieces go round square corners, at any angle of the building. At other corners they are cut. Soft patterns run on anywhere.
*   Where two walls laid in opposite ways meet, pieces are mirrored at the corner.
*   A crack that follows `none` can be cut at a corner.
*   A turned pattern has a cut down one side of a column.
*   Feet of a cover take the nearest of 32 colours of the ground, and of 8 for cards.
*   `height` is worked out for every texel and nothing draws it yet.

## Every field

<!-- fields: made by surfaces_core::reference(); `cargo run --release -p surfaces_core_tests --example reference` prints it -->
#### Surface

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `format` | whole number | 1 | 1 to 1 | - | the surface | File format version, so old surfaces can be upgraded |
| `name` | text | empty |  | - | the surface | Shown in the editor; the file name when empty |
| `note` | text | empty |  | - | the surface | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `seeds` | whole numbers | [1.0, 2.0, 3.0, 4.0] | 0 to 1000000000 | - | the surface | Seeds the designer approved. A game can use only these, or any seed |
| `age` | number | 0.5 | 0 to 1 | - | the surface | 0 is newly laid and 1 a ruin. It moves every layer along its `with_age` |
| `age_by` | a map's name | empty |  | - | the surface | A map that says how old each place is, in place of `age` |
| `near` | number | 1 | 0.05 to 50 | m | the surface | How far from a wall's foot, top or corner `foot`, `top` and `corner` fade to 0 |
| `placement` | text | empty |  | - | the surface | A `.placement` file whose maps this surface may use too, so a floor is described once |

#### Base

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `colours` | colours | `585044`, `70665a` |  | - | `base` | What is under the pieces, dark to light, in broad patches. Laid over a mesh, the mesh's own colour |
| `size` | number | 2.3 | 0.05 to 100 | m | `base` | How large its patches are |
| `grit` | number | 0.2 | 0 to 1 | share | `base` | How much of it is strewn with small lumps, light on top and dark below |

#### Pattern

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `kind` | choice | `none` | `none`, `slabs`, `tiles`, `bricks`, `cobbles`, `planks`, `plates` | - | `pattern` | `slabs` are rough rows of many widths, `tiles` a square grid, `bricks` rows each half a brick on, `cobbles` rounded, `planks` long boards, `plates` panels, and `none` leaves the base |
| `size` | two numbers | [1.2, 0.8] | 0.05 to 50 | m | `pattern` | How long a piece is along its row, and across it. A cobble takes only the first |
| `gap` | number | 0.06 | 0 to 2 | m | `pattern` | How wide the joints are |
| `turn` | number | 0 | -180 to 180 | ° | `pattern` | How far the whole pattern is turned |
| `uneven` | number | 0.5 | 0 to 1 | - | `pattern` | How much the pieces differ in size and stray from their place |
| `rivets` | number | 0 | 0 to 5 | m | `pattern` | How far apart the rivets round each piece are; 0 for none |
| `reseed` | whole number | 0 | 0 to 1000000 | - | `pattern` | Reshuffles the pieces alone |

#### Colour

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `colours` | colours | `8c8880` |  | - | `pattern` | Each piece picks one |
| `chequer` | true or false | false |  | - | `pattern` | Pieces take the first two colours turn about, where they lie in a grid |
| `vary` | number | 0.12 | 0 to 1 | share | `pattern` | How much lighter or darker one piece is than the next |
| `joint` | colour | `4a4438` |  | - | `pattern` | What lies between the pieces |
| `veins` | number | 0 | 0 to 1 | share | `pattern` | How plain the veins in the pieces are |
| `vein` | colour | `ffffff` |  | - | `pattern` | The veins' colour |
| `grain` | number | 0 | 0 to 1 | share | `pattern` | How plain the lines along each piece are, as in sawn wood |
| `picture` | a picture's path | empty |  | - | mark layers | The path of your picture. It is not painted where that is see-through |
| `colours` | colours | `1e1a18` |  | - | crack layers | Its colour |
| `colours` | colours | `3a352e` |  | - | chip, stain, run layers | Its colours, one or a few by patches |
| `colours` | colours | `3c5a28`, `88a848` |  | - | growth layers | Its colours, dark to light, in clumps |
| `colours` | colours | `6a6252`, `8a806c` |  | - | dust layers | Its colours, dark to light |
| `colours` | colours | `c8c2b4` |  | - | worn layers | What it is worn toward |
| `strength` | number | 0.6 | 0 to 1 | share | crack, chip, stain, run layers | How far it hides what is under it |
| `strength` | number | 0.9 | 0 to 1 | share | growth, dust, mark layers | How far it hides what is under it |
| `strength` | number | 0.4 | 0 to 1 | share | worn layers | How far it hides what is under it |

#### Edge

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `edge` | number | 0.2 | 0 to 1 | share | `pattern` | How much lighter the edge the light catches is, and darker the other |
| `border` | number | 0 | 0 to 10 | m | `pattern` | How wide a plain band along the walls is; 0 for none. Floors only |
| `border_colour` | colour | `8c8880` |  | - | `pattern` | The band's colour |
| `width` | number | 0.02 | 0.001 to 1 | m | crack layers | How wide it is. It is never thinner than a texel |
| `spill` | number | 0.4 | 0 to 1 | - | missing layers | How far the base has drifted over the pieces beside a patch |
| `soft` | number | 0.5 | 0 to 1 | - | stain, dust, worn layers | How slowly it fades out at its edge |
| `soft` | number | 0 | 0 to 1 | - | growth layers | How slowly it fades out at its edge |
| `ragged` | number | 0.2 | 0 to 1 | - | stain, run, dust, worn layers | How broken up its edge is |
| `ragged` | number | 0.6 | 0 to 1 | - | chip, growth layers | How broken up its edge is |

#### How much

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `amount` | number | 0.3 | 0 to 1 | share | missing, crack, chip, stain, run, growth, dust, worn layers | How much of it there is at its oldest: about the share of the surface, or of the pieces, it takes |
| `amount` | number | 1 | 0 to 1 | share | mark layers | How much of the paint is left |
| `size` | number | 5 | 0.05 to 100 | m | missing layers | How large the patches of missing pieces are |
| `size` | number | 1.5 | 0.05 to 50 | m | crack layers | How long a crack is. One that follows `piece` crosses its piece instead |
| `size` | number | 0.12 | 0.01 to 5 | m | chip layers | How far in from its edge a piece is broken |
| `size` | number | 1.5 | 0.05 to 50 | m | stain, growth, dust, worn layers | How large its patches are |
| `size` | number | 0.17 | 0.01 to 5 | m | run layers | How wide a streak is |
| `size` | number | 1 | 0.02 to 50 | m | mark layers | How wide the picture is |
| `length` | number | 2 | 0.05 to 50 | m | run layers | How long the longest streak is |
| `single` | number | 0 | 0 to 1 | share | missing layers | The chance of any other piece being gone by itself |
| `forks` | number | 0.4 | 0 to 1 | share | crack layers | How many of the cracks fork |
| `with_age` | curve | [[0.0, 0.0], [1.0, 1.0]] | 0 to 1 | - | missing, crack, chip, stain, run, growth, dust, worn layers | How much of `amount` there is by each age. Wear never heals, so where it falls it stays at its highest |
| `with_age` | curve | 1 throughout | 0 to 1 | - | mark layers | How much of `amount` there is by each age. A mark may fade |
| `reseed` | whole number | 0 | 0 to 1000000 | - | all layers | Reshuffles this layer alone |

#### Where

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `follows` | choice | `none` | `none`, `piece`, `joints`, `edges` | - | stain, run, growth, worn layers | `piece` keeps it inside one, `joints` to the gaps and what is next to them, `edges` to the pieces' edges, and `none` runs over them all |
| `follows` | choice | `piece` | `none`, `piece`, `joints`, `edges` | - | crack layers | `piece` keeps each crack inside one, `joints` to the gaps, `edges` to the pieces' edges, and `none` runs over them all |
| `follows` | choice | `joints` | `none`, `piece`, `joints`, `edges` | - | dust layers | `joints` gathers in the gaps as well as in corners, `edges` along the pieces' edges, `piece` inside one, and `none` in corners first and then all over |
| `spread` | number | 0.25 | 0.01 to 10 | m | crack, stain, growth, dust, worn layers | How far from the joints or edges it follows it can reach |
| `needs` | maps and ranges | none | 0 to 1 | - | all layers | Never where a map is outside its range. A map of the ground, or `up`, `foot`, `top`, `corner`, `faces_up` or `shade` |
| `likes` | maps, `at` and `weight` | none | 0 to 1 | - | all layers | The value it prefers of each map, and how much it matters: the further off, the less there is |
| `clear` | shapes and distances | none | 0 to 1000 | m | all layers | Distance it keeps from each named shape of the space |
| `at` | a shape's name | empty |  | - | mark layers | The shape, the spot on a wall or the placement's rule it is painted at. Empty paints one in the middle of the floor and of each wall |
| `at` | a shape's name | empty |  | - | run layers | The shape or the spot on a wall it starts from, instead of an edge |
| `offset` | two numbers | [0.0, 0.0] | -50 to 50 | m | mark layers | How far from there it is painted: across, and down or along |
| `turn` | number | 0 | -180 to 180 | ° | mark layers | How far it is turned |
| `rises` | true or false | false |  | - | run layers | Goes up and widens, as what a flame leaves over it does |
| `leaves` | text | empty |  | - | all layers | The name of a map of it, for a cover or a placement to read |

<!-- end of fields -->
