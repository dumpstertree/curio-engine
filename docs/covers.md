# Covers

Ground covered in huge numbers of small, simple things: grass, moss, clover, fallen leaves, gravel, snow crust, fur
(f-pmkx). A `.cover` file holds layers of elements that follow shared patterns over the ground, so neighbours agree on
height, lean and colour, and no clumps, tiles or seams show. The same file, ground and seed always grow the same.

The engine offers strands, cards and chips, not subjects: a meadow is only an example design.

| Package | What it owns |
| --- | --- |
| `optional_systems/covers_core` | The `.cover` format, checking it, growing elements, meshes, near and far, the stain. No engine or GPU. |
| `optional_systems/covers` | The `Cover` facet, the `CoverAsset`, the material, and the tiles near the camera. |
| `optional_systems/covers_editor` | The editor plugin: the designer, and `Cover` facets drawn in compositions. |

Values, colours and seeded choices are in `optional_systems/design_core`, shared with [plants](plants.md) and
[piles](piles.md); the reading of `.glb` and picture files is in `optional_systems/design_assets`. The ground, its maps and
its shapes are [placement](placement.md)'s own. A game that does not link `covers` pays nothing for it.

Which one to use: if you would ever point at one of them, it is a plant. If it lies in a heap, it is a pile. If it is a
surface, it is a cover.

## Making a meadow, start to finish

1.  **Start a file.** In the Asset tab, right-click a folder (or use the + button) and pick **New Cover**, then a starting
    point: Empty, Lawn, Meadow, Dry grass, Moss, Clover, Leaf litter, Gravel, Snow crust or Fur. Choosing a `.cover` file
    opens the designer: layers and fields on the left, the 3D view in the middle, cost and seeds below, the inspector on
    the right. The view starts at a person's eye height, because cover judged from above always misleads.
2.  **Add a layer.** **+ Add layer**, then `strand`, `card`, `chip` or `model`. Set its `density` and its sizes. The view
    follows every slider as it is dragged. A field changed from its default is marked, and ↺ puts the default back.
3.  **Make neighbours agree.** **+ Add field** adds a smooth pattern over the ground. Under any number that can follow one,
    pick it in the **follow** menu; a small `~` then shows beside that number. Let `height` follow one field and
    `colour_by` another.
4.  **Shape the field.** Choose it, and it is laid over the ground as a heat map. Drag the line's end to change its size.
    `from` and `to` are what it multiplies a number by at its lowest and highest. **With the cover** shows both at once.
5.  **Make it lean.** Give a field some `turn`, and let `bend` follow it: strands then bend its way, which swings to either
    side of `heading`. Arrows show the way. Without it each strand bends its own way.
6.  **Shape one element.** Tick **One up close**, or right-click a layer, and drag the handles for height, width and bend.
7.  **Say where it grows.** `needs`, `likes` and `clear` name fields, maps and shapes. `needs: { tall: [0, 0.4] }` grows
    only where the field `tall` is low. **Space** tries it on placement's sample grounds or any `.space` of the project.
8.  **Check it from far off.** **Distance** walks the camera back. **Split** shows the same ground near and far, side by
    side. The view **Near, middle, far** colours each tile by its detail.
9.  **Mind the cost.** The line under the view says what is drawn, and the table what each layer costs. Over
    `max_triangles` it says which layer costs the most.
10. **Judge it by its worst ground.** Star the good seeds in the strip to put them in `seeds`.

Clicking the cover in the view chooses its layer. F stands you back at eye height. Delete, Ctrl+D, Ctrl+C and Ctrl+V
delete, duplicate, copy and paste a layer or a field, also into another file.

## How a cover is described

```yaml
format: 1
name: Meadow
fields:
  tall: { size: 4, from: 0.4, to: 1 }       # wide swells across the ground
  lean: { size: 7, turn: 40 }
  hue:  { size: 9 }
layers:
  - id: grass
    element: strand
    density: 190                            # to a square metre
    height: { value: 0.5, vary: 0.25, by: tall }
    width: 0.03
    bend: { value: 0.35, by: lean }
    colours: [["1e3416", "6e9a3a"], ["243c18", "86a848"]]
    colour_by: hue
  - id: clover
    element: card
    density: 45
    needs: { tall: [0, 0.4] }               # only where the grass is short
```

A number is plain, or `{ value, vary, by }`: `vary` is how far it strays at random, as a share of it, and `by` the field it
follows. A field counts from 0 to 1 in `needs`, `likes` and `colour_by`, before its `from` and `to`.

`needs` and `likes` look a name up among the file's fields, then its own `maps`, then those of the `placement` it names,
then traces, then the space's maps. `maps` are written exactly as in a [`.placement` file](placement.md); the designer
lists them but does not edit them.

A layer's `id` is fixed: its random choices are drawn from it. Renaming in the editor sets `name` and leaves the `id`.
Changing one layer, or how dense it is, moves nothing that stays.

**Edges** grow shorter first and then thinner over `edge` metres: at closed ground, at the space's side, at `clear` shapes,
at `gaps`, and where a `needs` runs out.

## Light and wind

Covers are drawn with the [vegetation shader](vegetation.md), and sway in the scene's one wind (`SysRecordWind`). Each layer has:

*   Under *Light*: `through`, `through_tint`, `wrap`, `sheen` and `inner_dark`. A meadow glows when it is looked at against
    the sun; raise `through` for thin blades, and lower it for thick moss. `inner_dark` darkens the foot of each blade in the
    shade alone, where `under_dark` is painted on and darkens sunlight too. `glow_through` is only paint, whatever the light.
*   Under *Wind*: `wind` and `stiffness`. Strands bend in an arc from their root and keep their length; cards bend as far as
    they stand up. Chips and models have `wind`, `through` and `wrap` at 0, as stones do; fallen leaves want some `through`.
*   Under *Colour*: `variation` and `variation_size`, for a field that is not one green.

The stain takes light as the layers over it do, so what is left of a cover far off is as bright as it is near. The **Wind**
slider over the view tries a cover in more or less of a wind.

## Near and far

Every element has its own fixed distance to sink into the ground at, so a cover thins gradually. Out to `near` all of it is
drawn. From there to `far` it thins in `steps`, and what is left is drawn wider to make up for it. Past `far` only the
stain is left: the ground, coloured to match. Nothing is drawn thinner than `min_pixels` at the game's own resolution.

Detail is chosen for each 4 by 4 metre tile, so at any one moment two tiles beside each other can be a step apart.

## Using it in a game

Put a `Cover` facet beside a `Transform3D`:

| Field | What it does |
| --- | --- |
| `cover` | The `.cover` asset |
| `space` | The `.space` it grows on; a flat patch without one |
| `width`, `depth` | The patch's size in metres, about the form |
| `seed` | Which one; 0 picks one from where it first stands in the world, and keeps it when it moves |
| `approved_only` | Seeds count through the designer's `seeds` only |
| `lines` | How many lines high the game draws, for `min_pixels`; 0 takes 1080 |
| `stain` | Pixels to a metre of the stain laid over the ground; 0 leaves the ground to the game |
| `ground` | The ground's own colour, for the stain to blend with. Without it the stain is broken up into pixels |
| `tint` | A colour it leans to, as far as its alpha says |
| `cast_shadows` | Off unless asked for: its shadows are small and there are many |

A game that already describes its floor for placement hands the same thing over in code:

```rust
let mut cover = Cover::new(asset);
cover.set_ground(Ground {
    placed: Some(Arc::new(placed)),    // what placement left: its traces
    placement: Some(Arc::new(rules)),  // its maps, used by name
    map_seed: Some(seed),              // the seed they were made with
    ..Ground::new(space)
});
let here = cover.at(x, z);      // height, density, thick, kind, and each layer: once it has been drawn
```

Or take the plain data, with no facet:

```rust
let grown = asset.grow(&ground, &CoverOptions::seed(7));
for ((tile, step), mesh) in grown.in_reach(eye).iter().zip(grown.build(&grown.in_reach(eye))) {
    // mesh.vertices are measured from grown.origin(*tile), and coloured from grown.picture()
    // each sheet is there once for both its sides; grown.foliage says how each layer takes light and wind
}
let floor = grown.stain(min, max, 4.0).over(ground_colour); // a picture of the ground
```

`Ground::colour` takes a `GroundColour`, which is asked for the ground's colour at each root in place of `ground_colour`: a
[surface](surfaces.md) under the cover answers it.

`Ground::endless()` is open ground without an end: any square metre of it can be asked for by itself.

**Covers that share a ground.** `leaves` names a trace. `Cover::leave_in(&mut placed)` in `covers_core` adds it to what is
placed, and the next cover, or a placement, reads it by that name.

## What later work can rely on

None of this burns or parts yet. The core keeps what that needs, so it can be added without changing a file:

| For | What is there now |
| --- | --- |
| Pressing, cutting, burning, freezing | `presses`, `rises`, `cuts`, `burns`, `regrows`, `burnt_colours`, `frozen_colours` are read and kept, and do nothing |
| No end | Any square metre is worked out from its place and the seed alone |
| Any surface | A `Root` has a place, a way up and a way ahead; making an element never takes up for up |
| Painting | A field's `paint` lays a map of the space over it |
| Several covers | `leaves`, and traces read by name |

## Gotchas

*   A broken or out of range file never panics: it falls back and says what it changed (`CoverAsset::fixes`,
    `Cover::fixes`, and the designer's *things were put right*).
*   The editor rewrites the file, so YAML comments are lost; keep notes in `note`.
*   In a composition, a facet's fields start from zero, as every facet's do: set `stain: 4` there to colour the ground.
*   Density is per square metre and nothing caps it in a game. The designer shows only the nearest ground once a cover is
    too thick to show at once, and says so.
*   A `model` keeps its own colours; `tint` still reaches it.
*   The side of a space counts as an edge, so a cover grows shorter toward it.

## Every field

<!-- fields: made by covers_core::reference(); `cargo run --release -p covers_core_tests --example reference` prints it -->
#### Cover

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `format` | whole number | 1 | 1 to 1 | - | the cover | File format version, so old covers can be upgraded |
| `name` | text | empty |  | - | the cover | Shown in the editor; the file name when empty |
| `note` | text | empty |  | - | the cover | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `seeds` | whole numbers | [1.0, 2.0, 3.0, 4.0] | 0 to 1000000000 | - | the cover | Seeds the designer approved. A game can use only these, or any seed |
| `placement` | text | empty |  | - | the cover | A `.placement` file whose maps this cover may use too, so a floor is described once |
| `leaves` | text | empty |  | - | the cover | The trace it leaves where it grows, for another cover or a placement to read |
| `max_triangles` | whole number | 3000 | 1 to 1000000 | triangles | the cover | Budget for a square metre close by. The editor warns above it |

#### Near and far

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `near` | number | 8 | 0 to 1000 | m | the cover | Every element is drawn out to here |
| `far` | number | 40 | 1 to 2000 | m | the cover | Nothing is drawn past here but the ground's own colour, stained to match |
| `steps` | whole number | 12 | 2 to 24 | - | the cover | In how many steps it thins between the two. More are smoother, and build more often |
| `min_pixels` | number | 1 | 0 to 8 | pixels | the cover | Nothing is drawn thinner than this, so it does not turn to noise at a low resolution |

#### Ground

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `ground_colour` | colour or none | none |  | - | the cover | The ground's own colour, that feet blend into with `ground_blend` |
| `stain` | number | 0.8 | 0 to 1 | share | all layers | How far it colours the ground beneath it, which is all that is left of it far off |

#### Field

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `size` | number | 4 | 0.05 to 1000 | m | a field | How far apart its highs and lows are |
| `from` | number | 0 | 0 to 4 | × | a field | What it multiplies a number that follows it by, at its lowest |
| `to` | number | 1 | 0 to 4 | × | a field | What it multiplies a number that follows it by, at its highest |
| `curve` | curve | [[0.0, 0.0], [1.0, 1.0]] | 0 to 1 | - | a field | Reshapes it, from its lowest to its highest |
| `turn` | number | 0 | 0 to 180 | ° | a field | How far the way it points swings to either side of `heading`. What bends by a field that turns bends that way; 0 leaves each to bend its own way |
| `heading` | number | 0 | 0 to 360 | ° | a field | The way it points when it turns: 0 is +z and 90 is +x |
| `paint` | text | empty |  | - | a field | A map laid over it, such as one painted by hand: 0.5 leaves it as it is, less lowers it and more raises it |
| `reseed` | whole number | 0 | 0 to 1000000 | - | a field | Reshuffles this field alone |

#### How much

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `density` | follows | 100 | 0 to 4000 | to a m² | all layers | How many grow on a square metre |
| `gaps` | number | 0 | 0 to 1 | share | all layers | Share of the ground left in bare patches |
| `gap_size` | number | 1.5 | 0.05 to 100 | m | all layers | How large the bare patches are |
| `clump` | number | 0 | 0 to 1 | - | all layers | 0 is even, 1 is drawn together in tufts |
| `clump_size` | number | 0.4 | 0.05 to 10 | m | all layers | How far apart the tufts are |
| `reseed` | whole number | 0 | 0 to 1000000 | - | all layers | Reshuffles this layer alone |

#### Where

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `needs` | maps and ranges | none | 0 to 1 | - | all layers | Never grows where a map or a field is outside its range. A field counts from 0 to 1 here, before its `from` and `to` |
| `likes` | maps, `at` and `weight` | none | 0 to 1 | - | all layers | The value it prefers of each map or field, and how much it matters: the further off, the thinner it grows |
| `clear` | shapes and distances | none | 0 to 1000 | m | all layers | Distance it keeps from each named shape of the space |
| `edge` | number | 0.6 | 0 to 5 | m | all layers | How wide its edge is: it grows shorter first, then thinner |

#### Shape

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `height` | varies, follows | 0.3, vary 0.2 | 0.002 to 20 | m | strand layers | How long it is from foot to tip |
| `width` | varies, follows | 0.02 | 0.0005 to 2 | m | strand layers | How wide it is at its foot |
| `bend` | varies, follows | 0.3, vary 0.3 | 0 to 1 | - | strand layers | How far it bends over: 0 straight up, 1 hanging down. By a field that turns, it bends that way too |
| `curl` | varies, follows | 0 | 0 to 1 | - | strand layers | How far its tip curls over by itself |
| `segments` | whole number | 2 | 1 to 6 | - | strand layers | How many pieces it bends in. The first costs 1 triangle and each more another 2 |
| `taper` | number | 1 | 0 to 1 | - | strand layers | 1 narrows to a point, 0 stays as wide |
| `size` | varies, follows | 0.1, vary 0.2 | 0.002 to 10 | m | card layers | How large it is |
| `picture` | choice or path | `round` | `round`, `pointed`, `lobed`, `spray`, or a path | - | card layers | `round`, `pointed`, `lobed` (see `lobes`), `spray` (several thin ones from one foot), or the path of a picture of your own, cut out where it is see-through |
| `lobes` | whole number | 3 | 1 to 9 | - | card layers | How many a `lobed` or `spray` picture has |
| `upright` | varies, follows | 0.5, vary 0.3 | 0 to 1 | - | card layers | 0 lies on the ground, 1 stands |
| `size` | varies, follows | 0.06, vary 0.3 | 0.002 to 10 | m | chip layers | Its longest side |
| `long` | varies, follows | 1.4 | 1 to 8 | × | chip layers | Its length as a multiple of its width |
| `thick` | varies, follows | 0 | 0 to 1 | share | chip layers | Its thickness as a share of its size. 0 is a sheet, and costs the least |
| `sides` | whole number | 5 | 3 to 10 | - | chip layers | How many corners it has |
| `flat` | number | 1 | 0 to 1 | share | chip layers | Share of them that lie flat. The rest lie any way up |
| `tilt` | varies, follows | 12, vary 1 | 0 to 90 | ° | chip, model layers | How far those that lie flat stray from it |
| `models` | paths and weights | none | 0 to 100 | - | model layers | Your `.glb` files, each with how often it is picked |
| `size` | varies, follows | 0.1, vary 0.2 | 0.002 to 10 | m | model layers | Its longest side |

#### Colour

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `colours` | colour pairs | `2c3a1c` to `7c9440` |  | - | all layers | Pairs from root to tip. Each picks one, or `colour_by` runs through them |
| `colour_by` | a field's name | empty |  | - | all layers | The field that says which pair, from the first at its lowest to the last at its highest |
| `vary` | number | 0.1 | 0 to 1 | share | all layers | How far each one's shade strays |
| `ground_blend` | number | 0 | 0 to 1 | share | all layers | Share of its height over which its foot takes the cover's `ground_colour` |
| `tint` | colour or none | none |  | - | all layers | A colour it leans to |
| `tint_amount` | number | 0 | 0 to 1 | share | all layers | How far it leans to `tint` |
| `under_dark` | number | 0.35 | 0 to 1 | share | all layers | How much darker it gets toward the root, where others stand round it |
| `variation` | number | 0 | 0 to 1 | share | all layers | How far its colour drifts across the world, so a field is not one green |
| `variation_size` | number | 6 | 0.1 to 1000 | m | all layers | How wide the patches of that drift are |

#### Light

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `lit_as_ground` | number | 1 | 0 to 1 | share | all layers | 1 takes the light the ground takes, so it never goes black on one side; 0 is lit by its own shape |
| `glow_through` | number | 0.2 | 0 to 1 | share | all layers | How much paler its thin end is painted, whatever the light |
| `through` | number | 0.5 | 0 to 1 | share | strand, card layers | How much light passes through it, so it glows with the light behind it |
| `through` | number | 0 | 0 to 1 | share | chip, model layers | How much light passes through it: none for stones, some for fallen leaves |
| `through_tint` | colour or none | none |  | - | all layers | Tints that light, over its own colour |
| `wrap` | number | 0.4 | 0 to 1 | share | strand, card layers | How far light wraps round it. 0 cuts off hard, as on stone |
| `wrap` | number | 0 | 0 to 1 | share | chip, model layers | How far light wraps round it. 0 cuts off hard, as on stone |
| `sheen` | number | 0 | 0 to 1 | share | all layers | A soft highlight, for waxy or wet things |
| `inner_dark` | number | 0.5 | 0 to 1 | share | all layers | How much darker its foot is in the shade. The sun's own light is left alone, unlike with `under_dark` |

#### Wind

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `wind` | number | 1 | 0 to 2 | × | strand, card layers | Scales the scene's wind for this layer |
| `wind` | number | 0 | 0 to 2 | × | chip, model layers | Scales the scene's wind for this layer. Stones stand still; a mushroom may nod |
| `stiffness` | number | 0.5 | 0 to 1 | - | all layers | How hard it is to move: stiffer answers a gust less and slower |

#### What can happen to it

| Field | Takes | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `presses` | number | 1 | 0 to 1 | share | all layers | How flat a foot can press it. Nothing presses it yet |
| `rises` | number | 6 | 0 to 100000 | s | all layers | How long it takes to rise again. Nothing presses it yet |
| `cuts` | true or false | true |  | - | all layers | Whether it can be cut. Nothing cuts it yet |
| `burns` | number | 0 | 0 to 1 | - | all layers | How readily it burns. Nothing burns it yet |
| `regrows` | number | 0 | 0 to 10000 | days | all layers | How long it takes to grow back; 0 never does. Nothing takes it away yet |
| `burnt_colours` | colour pair | `0e0c0a` to `2c2622` |  | - | all layers | Root to tip once burnt. Nothing burns it yet |
| `frozen_colours` | colour pair | `7c8c98` to `dce8f0` |  | - | all layers | Root to tip once frozen. Nothing freezes it yet |

<!-- end of fields -->
