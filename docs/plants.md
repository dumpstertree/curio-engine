# Plants

Trees, bushes, ferns, ivy and other plants, designed in the Curio Editor and grown by a game from a seed (f-2va7). A
plant is a `.plant` file: a tree of **layers** (trunk, boughs, twigs, leaves) shaped by fields, never by hand. One file
grows as many different plants as there are seeds, and the same file, seed and surroundings always grow the same plant.

| Package | What it owns |
| --- | --- |
| `optional_systems/plants_core` | The `.plant` format, checking it, and growing meshes and a picture. No engine or GPU. |
| `optional_systems/plants` | The `Plant` facet, the `PlantAsset`, the two materials and the detail levels. |
| `optional_systems/plants_editor` | The editor plugin: the designer, and `Plant` facets drawn in compositions. |

Curves, varying numbers, colours, pictures, seeded choices and walls are in `optional_systems/design_core`, shared with
[piles](piles.md) and [covers](covers.md).

A game that does not link `plants` pays nothing for it.

## Making a tree, start to finish

1.  **Start a file.** In the Asset tab, right-click a folder (or use the + button) and pick **New Plant**, then a
    starting point: Empty, Oak, Birch, Pine, Willow, Blossom tree, Dead tree, Palm, Fern, Bush, Shrub, Sapling, Ivy or
    Hanging vine. Each is an ordinary `.plant` file. Choosing a `.plant` file opens the designer: the layers on the
    left, the 3D view in the middle, the seeds strip and readouts below, the inspector on the right.
2.  **Grow a trunk.** From Empty, click **+ Add layer** and pick `trunk` (or `climber` for ivy). Choose it and set its
    `length`, `width`, `wander` and `flare` in the inspector. The view follows every slider as it is dragged, before the
    file is saved; while dragging a slow plant, a reduced plant is shown and the full one comes back on release.
3.  **Add boughs.** With the trunk chosen, **+ Add layer** adds the new layer on it: pick `branch`. Under *Where it
    grows* set `count`, `from`/`to` and `arrange`; under *Shape* set `length`, `angle` and `gravity`. A field changed
    from its default is marked, and its ↺ button puts the default back. Hover a field for what it does and its units.
4.  **Add twigs and leaves.** Add a `branch` on the boughs (`length_by: parent` makes them a share of their bough), then
    a `cluster` (cards picturing many leaves, cheap and good for stylised games) or `leaf` layer on the twigs. Right-click
    a layer to rename, duplicate, copy, paste, delete, move it, show it alone, or add a layer on it; drag a layer onto
    another to give it a new parent; untick it to switch it off.
5.  **Shape the crown.** Click **CROWN** under the layers and pick an `outline`. The outline is drawn as rings in the
    view while the crown is chosen. `drawn` takes a curve: tick *Draw the crown* and drag its points over the view.
    `hollow` and `gaps` thin the leaves inside and break the crown into masses.
6.  **Colour it.** **COLOURS** holds the bark style and colours and the leaf colour pairs; `leaf.inside_dark`,
    `leaf.top_light` and `leaf.soft_light` are what make a crown read as one mass rather than spiky cards.
7.  **Judge it by its worst plant.** The seeds strip shows several seeds side by side; click one to look at it, and
    star the good ones to put them in `seeds`. Shuffle tries others.
8.  **Check it as the game sees it.** Tick **Game look** (a low resolution, 270 lines by default) and **Distance** to see
    each detail level at the size it is really seen. The readouts give triangles, stems, leaves and draw calls for each
    level, the time to grow, height and crown width; over `max_triangles` they say which layer costs the most.
    **DETAIL LEVELS** sets the levels and `flat_from`; **AGE AND STATE** sets `age`, `health`, `season` and named
    states such as `autumn` that a game can ask for.
9.  Save. Undo, redo and unsaved changes are the editor's own; dragging a slider is one step of undo.

Clicking a branch or leaf in the view chooses its layer, which is then drawn brighter. The view menu has lit, plain
shape, wireframe, leaf shading, wind weights and one colour for each layer. A climber is shown on a test corner whose
two walls, floor and ceiling can each be switched off; a figure 1.75 m tall stands beside the plant for scale, and the
sun direction and light colour can be changed to try it in.

## Light and wind

Plants are drawn with the [vegetation shader](vegetation.md), bark and leaves alike.

*   **Light through leaves.** Each `leaf`, `cluster`, `frond` and `bloom` layer has `through`, `through_tint`, `wrap`, `sheen`
    and `inner_dark` under *Light*, so a waxy ivy (`through: 0.2, sheen: 0.6`) and a papery fern (`through: 0.8`) differ. Put
    the sun behind the plant in the view to judge them. `bark.sheen` is for wet bark.
*   **Darker inside.** `inner_dark` darkens only the shade deep in the crown. `leaf.inside_dark` is painted into the picture and
    so darkens sunlight too: with both, lower that one.
*   **A crown as one soft mass.** `leaf.soft_light` turns the normal of each corner of a `leaf` or `cluster` out from the
    middle of the crown, so light runs smoothly over leaves and bunches that touch. That middle is of the leaves that grew,
    not of the outline, so a tree may stop short of its outline. What noise is left is leaves shading each other, and leaves painted light and dark. `shade_from` (on `leaf`, `cluster`, `frond` and `bloom`) is how far toward a
    light nothing shades them: about as far as the crown is wide, the crown does not shade itself but still shades the ground.
    A wall or another tree that near does not shade it either, so raise it no further than it needs. `contrast` on a
    `cluster` is how far the leaves in its made picture differ, down to one flat colour at 0. A soft, stylised tree has
    `leaf.soft_light: 1`, `shade_from: 6` and `contrast: 0`. The designer draws no shadows, so judge `shade_from` in the game.
*   **Wind.** The scene's wind is the game's (`SysRecordWind`). **WIND** says how the plant answers: `sway` for the whole,
    `branch_sway` for its branches, `flutter` for its leaves, `stiff`, and `wind` to scale it all. These are the whole
    plant's, so a leaf never leaves its twig. The **Wind** slider over the view tries it in more or less of a wind.
*   **Colour.** `variation` lets plants drift in colour with where they stand, so a wood is not one green.

## How a number works

A field's **kind** says how it may be set: **N** one plain number, choice or colour (`sides: 6`); **R** a value that
varies at random, `{ value: 2.4, vary: 0.3 }`; **P** R plus a curve over where on the parent it grows (0 the base, 1 the
tip); **S** R plus a curve along its own length. `vary` is a share of the value, or degrees for an angle. A curve is a
list of points that multiplies the value: `along: [[0, 1.0], [0.6, 0.7], [1, 0.2]]`. A field left out takes its
default. Every length is in metres before the plant's `scale`.

```yaml
format: 1
name: Chapel blossom
seeds: [3, 8, 11, 20]
crown: { outline: umbrella, height: 4.5, width: 5.5, base: 2.2 }
layers:
  - id: trunk
    type: trunk
    length: { value: 3.2, vary: 0.2 }
    layers:
      - id: boughs
        type: branch
        count: 7
        from: 0.5
        length: { value: 2.6, vary: 0.25, along: [[0, 1.0], [1, 0.5]] }
        layers:
          - { id: blossom, type: cluster, count: 3, at_tip: true }
```

A layer's `id` is fixed: its random choices are drawn from it, so editing one layer leaves the others as they were.
`reseed` reshuffles one layer alone.

## Using it in a game

Put a `Plant` facet beside a `Transform3D`:

| Field | What it does |
| --- | --- |
| `plant` | The `.plant` asset |
| `seed` | Which plant; 0 picks one from where it first stands in the world, and keeps it when it moves |
| `approved_only` | Seeds count through the designer's `seeds` only |
| `state` | One of the plant's named states, or empty |
| `scale`, `age`, `leafiness`, `season` | In place of the plant's own; empty keeps it |
| `tint` | A colour the leaves lean to, as far as its alpha says |
| `cast_shadows` | On or off |

The `plants::habit::draw_plants` habit grows each plant once (again only when a field it grows by changes) and draws the
detail level its distance from the camera calls for, fading from one to the next over `level_fade` metres. To merge many plants into one mesh instead, take the plain data:

```rust
let asset: Arc<PlantAsset> = Assets::load_asset(&uid);
let grown = asset.grow(&GrowOptions { seed: 7, ..Default::default() });
// grown.levels[i].bark and .leaves: positions, normals, uvs, wind weights, by layer; grown.picture: their RGBA picture
// grown.foliage and grown.bark: how each layer, and all the bark, takes light and wind
// grown.trunk_radius, crown_radius, height, crown_base; grown.points (branch tips); grown.fixes
let model = PlantModel::new(grown); // or this, for engine meshes and materials ready to draw
```

`GrowOptions::surroundings` gives the plant a `bounds` box it never leaves (it bends, then shortens, then grows smaller),
`surfaces` for climbers (pieces of wall, floor and ceiling; those sharing an edge are joined), `obstacles` stems bend
round, `clear_below` (nothing but the trunk reaches below it), `lamps` leaves turn to, its own `sun`, and the ground's
height and slope.

`plants::vegetation_vertex` and `plants::foliage_settings` turn that data into what the vegetation shader takes.

Leaf meshes use a material with `cutout_shadows` set, so their shadows follow the picture, from the sun and from lamps.
Any material can set it.

## Gotchas

*   A broken or out of range file never panics: it falls back and says what it changed (`PlantAsset::fixes`,
    `Grown::fixes`, and the designer's *things were put right*).
*   The editor rewrites the file, so YAML comments are lost; keep notes in `note`.
*   The meshes in `Grown` hold each leaf once for both its sides: draw them without leaving out backs, or with the
    [vegetation shader](vegetation.md), as `PlantModel` does.
*   A model hung on a plant (a `mesh` layer) does not sway with its twig, and a plant's shadow stands still.
*   In a composition, a facet's fields start from zero, as every facet's do: set `cast_shadows: true` there.
*   A picture named by a field (a leaf outline, a cluster picture, a bark texture) must be in the asset manifest.
*   A climber with no surface within a metre of its root grows nothing, and says so.

## Every field

<!-- fields: made by plants_core::reference(); `cargo run --release -p plants_core_tests --example reference` prints it -->
#### Plant

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `format` | N | 1 | 1 to 1 | - | the plant | File format version, so old plants can be upgraded |
| `name` | N | empty |  | - | the plant | Shown in the editor; the file name when empty |
| `note` | N | empty |  | - | the plant | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `scale` | R | 1, vary 0.15 | 0.01 to 100 | × | the plant | Size of the whole plant |
| `seeds` | N | [1, 2, 3, 4] |  | - | the plant | Seeds the designer approved. A game can use only these, or any seed |
| `sun` | N | [0.2, 1, 0.3] | -1 to 1 | - | the plant | Direction leaves and stems turn to, unless the game gives its own |
| `max_triangles` | N | 6000 | 10 to 10000000 | triangles | the plant | Budget for the full detail plant. The editor warns above it |

#### Where it grows

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `count_by` | N | `total` | `total`, `per_metre` | - | branch, root, leaf, cluster, frond, bloom, mesh | `total` on each parent, or `per_metre` of parent |
| `count` | P | 8 | 0 to 500 | - | branch, root, leaf, cluster, frond, bloom, mesh | How many; the curve thins them out over the parent |
| `from` | N | 0.3 | 0 to 1 | share | branch, root, leaf, cluster, frond, bloom, mesh | Where on the parent they start, 0 its base |
| `to` | N | 1 | 0 to 1 | share | branch, root, leaf, cluster, frond, bloom, mesh | Where on the parent they end, 1 its tip |
| `arrange` | N | `spiral` | `spiral`, `alternate`, `opposite`, `whorl`, `random` | - | branch, root, leaf, cluster, frond, bloom, mesh | How they are set round the parent |
| `per_whorl` | N | 3 | 1 to 12 | - | branch, root, leaf, cluster, frond, bloom, mesh | How many in each ring, for `whorl` |
| `roll` | R | 137.5 | -360 to 360 | ° | branch, root, leaf, cluster, frond, bloom, mesh | Turn round the parent from one to the next |
| `side` | N | 0 | -1 to 1 | - | branch, root, leaf, cluster, frond, bloom, mesh | -1 only under the parent, 1 only on top, 0 all round |
| `chance` | P | 1 | 0 to 1 | share | branch, root, leaf, cluster, frond, bloom, mesh | Chance that each one grows |
| `at_tip` | N | false |  | - | branch, root, leaf, cluster, frond, bloom, mesh | Also grow one at the parent's very end |
| `reseed` | N | 0 | 0 to 1000000 | - | trunk, branch, root, leaf, cluster, frond, bloom, climber, mesh | Reshuffles this layer alone |

#### Shape

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `stems` | R | 1 | 1 to 12 | - | trunk | How many rise from the ground |
| `spread` | R | 0.2 | 0 to 20 | m | trunk | How far apart they stand |
| `length_by` | N | `metres` | `metres`, `parent` | - | branch, root, frond | `metres`, or `parent` for a share of the parent's length |
| `length` | P | 4 | 0 to 100 | m | trunk, branch, root, frond, climber | How long (a share of the parent with `length_by: parent`) |
| `angle` | P | 55 | 0 to 180 | ° | branch, root, frond | Angle away from the parent where it leaves it |
| `width` | P | 0.3 | 0.001 to 10 | m | trunk, branch, root, frond, climber | Thickness at its base. Never thicker than the parent at that point |
| `taper` | S | 1, curve [[0.0, 1.0], [1.0, 0.1]] | 0 to 4 | × | trunk, branch, root, frond, climber | Thickness along it |
| `bend` | S | 0 | -360 to 360 | ° | trunk, branch, root, frond, climber | A steady curve along its length |
| `gravity` | S | 0 | -4 to 4 | - | trunk, branch, root, frond, climber | Above 0 droops, below 0 reaches up |
| `to_light` | S | 0.2 | -2 to 4 | - | trunk, branch, root, frond, climber | How far it turns to the sun |
| `wander` | S | 0.15 | 0 to 4 | - | trunk, branch, root, frond, climber | How much it strays from side to side |
| `wander_size` | N | 1 | 0.01 to 100 | m | trunk, branch, root, frond, climber | Length of one stray: small is gnarled, large is a lazy curve |
| `kink` | R | 0 | 0 to 90 | ° | trunk, branch, root, frond, climber | A sharp change of direction at each segment, for angular trees |
| `twist` | S | 0 | -360 to 360 | °/m | trunk, branch, root, frond, climber | Turns the bark and side branches round the stem |

#### Forks, breaks

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `fork_chance` | P | 0 | 0 to 1 | share | trunk, branch, root, frond, climber | Chance that a stem splits in two |
| `fork_from` | N | 0.4 | 0 to 1 | share | trunk, branch, root, frond, climber | Nearest its base that a fork may come |
| `fork_angle` | R | 35 | 0 to 120 | ° | trunk, branch, root, frond, climber | Angle between the two |
| `fork_levels` | N | 1 | 0 to 4 | - | trunk, branch, root, frond, climber | How many times it may split again |
| `break_chance` | P | 0 | 0 to 1 | share | trunk, branch, root, frond, climber | Chance that it is a snapped stub |
| `break_at` | R | 0.4 | 0 to 1 | share | trunk, branch, root, frond, climber | Where along it, 0 to 1 |
| `break_rough` | N | 0.5 | 0 to 1 | - | trunk, branch, root, frond, climber | How jagged the end is |

#### Surface

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `sides` | N | 6 | 3 to 16 | - | trunk, branch, root, frond, climber | Sides at the base |
| `segments` | N | 6 | 1 to 32 | - | trunk, branch, root, frond, climber | Cuts along its length |
| `flare` | N | 0 | 0 to 4 | × | trunk, climber | How far the foot of the trunk swells |
| `flare_height` | N | 0.4 | 0 to 10 | m | trunk, climber | How high the swelling reaches |
| `flare_lobes` | N | 5 | 0 to 12 | - | trunk, climber | Buttress ridges round the foot |
| `join` | N | 0.5 | 0 to 2 | - | branch, root, frond | How smoothly it swells into its parent, so branches do not look stuck on |
| `lumps` | S | 0 | 0 to 2 | - | trunk, branch, root, frond, climber | Lumps in the surface |
| `lump_size` | N | 0.4 | 0.01 to 10 | m | trunk, branch, root, frond, climber | Size of one lump |
| `knots` | R | 0 | 0 to 20 | per m | trunk, branch, root, frond, climber | Knots per metre |
| `flat_shaded` | N | false |  | - | trunk, branch, root, frond, climber | Hard facets for a low poly look |

#### Roots

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `hug_ground` | N | 1 | 0 to 1 | share | root | How closely it follows the ground |
| `sink` | S | 1, curve [[0.0, 0.0], [1.0, 1.0]] | 0 to 1 | share | root | How deep it is buried along its length |
| `arch` | R | 0 | 0 to 10 | m | root | How far it rises over the ground first, as a mangrove's does |

#### Climbing

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `climb` | S | 0.35 | -1 to 1 | - | climber | How strongly it heads upward. 0 spreads every way, below 0 trails down |
| `reach` | R | 4 | 0.1 to 100 | m | climber | Farthest it gets from its root |
| `shoots` | P | 1.5 | 0 to 20 | per m | climber | Side shoots |
| `shoot_angle` | R | 35 | 0 to 90 | ° | climber | Angle a shoot leaves at |
| `shoot_levels` | N | 3 | 0 to 6 | - | climber | How many times shoots grow shoots |
| `cling` | N | 0.15 | 0 to 2 | m | climber | How far it stands off the surface, so rough stone does not poke through |
| `corners` | N | true |  | - | climber | It carries on round corners onto the next surface |
| `floor_reach` | N | 0.6 | 0 to 100 | m | climber | How far it creeps out over a floor |
| `ceiling_reach` | N | 0.9 | 0 to 100 | m | climber | How far it creeps out over a ceiling |
| `cover` | N | 0.5 | 0 to 1 | share | climber | How far it fills bare patches instead of crossing itself |
| `hang` | R | 0 | 0 to 1 | share | climber | Chance that a stem past an edge hangs free, as a vine, and does not stop there |

#### Leaf

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `size` | P | 0.3 | 0.005 to 20 | m | leaf | Base to tip |
| `wide` | R | 0.6 | 0.02 to 4 | share | leaf | Width as a share of its length |
| `outline` | N | `oval` | `oval`, `round`, `spear`, `heart`, `needle`, `lobed`, or a picture's path | - | leaf | Its shape, or a picture of the artist's |
| `widest` | N | 0.45 | 0.05 to 0.95 | share | leaf | Where along it is widest |
| `fold` | R | 0.15 | 0 to 1 | - | leaf | Fold along its middle |
| `curl` | R | 0.1 | -1 to 1 | - | leaf | How far its tip curls back |
| `stalk` | R | 0.03 | 0 to 2 | m | leaf | Length of its stalk |
| `angle` | P | 50 | 0 to 180 | ° | leaf, cluster, bloom, mesh | Angle from its twig |
| `to_light` | R | 0.5 | 0 to 1 | share | leaf, cluster, bloom | How far its face turns to the sun |
| `droop` | R | 0.2 | 0 to 1 | share | leaf, cluster | How far it hangs |
| `two_sided` | N | true |  | - | leaf, cluster, frond, bloom | Drawn from behind too. A `cross` always is |

#### Light

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `through` | N | 0.5 | 0 to 1 | share | leaf, cluster, frond, bloom | How much light passes through it, so it glows with the light behind it |
| `through_tint` | N | none |  | - | leaf, cluster, frond, bloom | Tints that light, over the leaf's own colour |
| `wrap` | N | 0.4 | 0 to 1 | share | leaf, cluster, frond, bloom | How far light wraps round it. 0 cuts off hard, as on stone |
| `sheen` | N | 0 | 0 to 1 | share | leaf, cluster, frond, bloom | A soft highlight, for waxy or wet leaves |
| `inner_dark` | N | 0.5 | 0 to 1 | share | leaf, cluster, frond, bloom | How much darker it is in the shade deep in the crown. The sun's own light is left alone, unlike with `leaf.inside_dark` |
| `shade_from` | N | 0 | 0 to 20 | m | leaf, cluster, frond, bloom | Nothing nearer than this toward the light shades it. As far as a crown is wide, its leaves are lit as one mass and it still shades the ground. Seen only in a game: the designer draws no shadows |

#### Cluster

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `form` | N | `cross` | `card`, `cross`, `dome`, `facets` | - | cluster | `card`, `cross` (crossed cards), `dome` (a bent shell) or `facets` (a low poly clump with no picture) |
| `size` | P | 1.2 | 0.01 to 20 | m | cluster | Across |
| `picture` | N | `made` | `made`, or a picture's path | - | cluster | `made` from this plant's own leaves, or a texture of the artist's |
| `leaves` | N | 24 | 1 to 200 | - | cluster | How many leaves the made picture shows |
| `contrast` | N | 1 | 0 to 1 | - | cluster | How far leaves in the made picture differ in light. 0 is one flat colour |
| `pixels` | N | 64 | 16 to 256 | px | cluster | Size of the made picture |
| `cards` | N | 2 | 2 to 3 | - | cluster | Cards in a `cross` |
| `bulge` | R | 0.3 | 0 to 1 | - | cluster | How rounded it is |
| `trim` | N | 0.8 | 0 to 1 | - | cluster | How closely the card is cut round its picture. Closer costs more triangles but gives better shadows |

#### Frond

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `blade` | N | `feather` | `feather`, `whole` | - | frond | `feather` (leaflets in pairs) or `whole` (one blade) |
| `leaflets` | N | 14 | 1 to 100 | pairs | frond | Pairs, for `feather` |
| `leaflet_size` | S | 0.3 | 0.005 to 10 | m | frond | Their length along the frond |
| `leaflet_wide` | N | 0.2 | 0.02 to 2 | share | frond | Width as a share of length |
| `blade_width` | S | 0.3 | 0.005 to 10 | m | frond | Width of a `whole` blade |
| `split` | N | 0 | 0 to 1 | share | frond | How torn a `whole` blade is, as a banana leaf's |

#### Bloom

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `form` | N | `flower` | `flower`, `ball`, `cone`, `bell`, `catkin` | - | bloom | Flowers, fruit, cones, bells or catkins |
| `size` | P | 0.12 | 0.005 to 10 | m | bloom | Across |
| `petals` | N | 5 | 1 to 32 | - | bloom | For `flower` and `bell` |
| `petal_wide` | N | 0.7 | 0.05 to 2 | share | bloom | For `flower` and `bell` |
| `cup` | N | 0.2 | 0 to 1 | - | bloom | How far the petals cup, for `flower` and `bell` |
| `colours` | N | `f4f0e8` to `f8d0dc` |  | - | bloom | Each plant picks one pair: middle to edge |
| `heart` | N | `e8c040` to `c09020` |  | - | bloom | Colours of its middle |
| `upright` | N | 0 | 0 to 1 | share | bloom, mesh | 0 follows its stem, 1 always hangs straight |

#### Mesh

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `model` | N | empty |  | - | mesh | The `.glb` hung there |
| `model_scale` | R | 1 | 0.001 to 100 | × | mesh | Its size |

#### Crown

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `crown.outline` | N | `none` | `none`, `round`, `egg`, `cone`, `column`, `umbrella`, `weeping`, `windswept`, `drawn` | - | the plant | The outline the whole tree is shaped to |
| `crown.drawn` | N | curve [[0.0, 0.4], [0.5, 1.0], [1.0, 0.3]] |  | share | the plant | For `drawn`: the crown's width over its height |
| `crown.height` | R | 5 | 0.1 to 100 | m | the plant | Height of the crown |
| `crown.width` | R | 4 | 0.1 to 100 | m | the plant | Width of the crown |
| `crown.base` | R | 2 | 0 to 100 | m | the plant | Height of its underside |
| `crown.lean` | N | [0, 0] | -50 to 50 | m | the plant | Metres its middle is pushed off the trunk |
| `crown.how` | N | `shorten` | `shorten`, `cut`, `bend` | - | the plant | `shorten` stems to fit, `cut` them at the edge, or `bend` them inward |
| `crown.strength` | N | 0.7 | 0 to 1 | share | the plant | 0 ignores the outline, 1 fits it exactly |
| `crown.hollow` | N | 0.4 | 0 to 1 | share | the plant | Share of the inside left without leaves. Saves triangles and lets light through |
| `crown.gaps` | N | 0.2 | 0 to 1 | share | the plant | How much the leaves break into separate masses with sky between |

#### Age and state

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `age` | N | 1 | 0 to 1 | share | the plant | 0 a sapling, 1 full grown. It grows trunk, boughs, twigs, then leaves |
| `leafiness` | N | 1 | 0 to 1 | share | the plant | Share of leaves kept. 0 is bare |
| `health` | N | 1 | 0 to 1 | share | the plant | Lower gives fewer leaves, more snapped branches and dry colours |
| `season` | N | 0 | 0 to 1 | share | the plant | Blend from the first set of leaf colours to the second |
| `moss` | N | 0 | 0 to 1 | share | the plant | Moss on the bark, on `bark.moss_side` |

#### Colours

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `bark.style` | N | `plain` | `plain`, `ridged`, `plates`, `rings`, `peeling`, or a picture's path | - | the plant | The bark's pattern, or a texture |
| `bark.colours` | N | `3a2a20` to `6e5444` |  | - | the plant | Dark cracks to pale ridges |
| `bark.tip_colours` | N | `4a3a2c` to `7a6450` |  | - | the plant | The same on the thinnest twigs |
| `bark.scale` | N | 0.5 | 0.01 to 20 | m | the plant | Size of the pattern |
| `bark.contrast` | N | 0.5 | 0 to 1 | share | the plant | Strength of the pattern |
| `bark.moss` | N | `3c5a28` to `6a8a3c` |  | - | the plant | Moss colours |
| `bark.moss_side` | N | `north` | `north`, `south`, `east`, `west`, `up` | - | the plant | The side moss grows on; north is -z |
| `leaf.colours` | N | `2e5a24` to `5a8a34` |  | - | the plant | Each leaf picks one pair: base to tip |
| `leaf.season_colours` | N | `a0522d` to `e0a040` |  | - | the plant | The second set, for `season` |
| `leaf.vary` | N | 0.1 | 0 to 1 | share | the plant | How far each leaf's shade strays |
| `leaf.inside_dark` | N | 0.4 | 0 to 1 | share | the plant | How much darker leaves deep in the crown are |
| `leaf.top_light` | N | 0.2 | 0 to 1 | share | the plant | How much paler the top of the crown is |
| `leaf.soft_light` | N | 0.7 | 0 to 1 | share | the plant | How far leaves are lit as one rounded crown instead of one by one. This stops a crown looking spiky |
| `ground_colour` | N | none |  | - | the plant | Colour the foot fades into |
| `ground_blend` | N | 0.4 | 0 to 10 | m | the plant | Over what height the foot fades |
| `bark.sheen` | N | 0 | 0 to 1 | share | the plant | A soft highlight, for wet or smooth bark |
| `variation` | N | 0 | 0 to 1 | share | the plant | How far its colour drifts with where it stands, so a wood is not one green |
| `variation_size` | N | 6 | 0.1 to 1000 | m | the plant | How wide the patches of that drift are |
| `tint` | N | none |  | - | the plant | A colour the game leans the leaves to |
| `tint_amount` | N | 0 | 0 to 1 | share | the plant | How far leaves lean to `tint` |

#### Wind

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `sway` | N | 0.3 | 0 to 1 | - | the plant | How far the whole tree leans |
| `branch_sway` | S | 0.4 | 0 to 1 | - | the plant | How far each branch moves, along its length |
| `flutter` | N | 0.3 | 0 to 1 | - | the plant | How much single leaves tremble, more the larger they are |
| `stiff` | N | 0.5 | 0 to 1 | - | the plant | How hard it is to move: stiffer answers a gust less and slower |
| `wind` | N | 1 | 0 to 2 | × | the plant | Scales the scene's wind for the whole plant, so bark and leaves stay together |

#### Detail levels

| Field | Kind | Default | Range | Units | On | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `level_fade` | N | 1.5 | 0 to 100 | m | the plant | Over how many metres one level fades into the next. 0 switches at once |
| `flat_from` | N | none | 0 to 10000 | m | the plant | Distance past which it is a flat picture |

<!-- end of fields -->
