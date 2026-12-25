# Placement

Fills a space with things so that it looks deliberate: trees on a hill, crates in a warehouse, enemies in an arena,
stars on a map (f-yy7f). A game describes a **space** and gives a seed. A `.placement` file, made in the Curio Editor
beside a live view, says what goes where. The game gets back a list and does what it likes with it.

Nothing here knows what the things are. The names of shapes, maps, tags, traces and things are the game's and the
designer's, and any text will do.

| Package | What it owns |
| --- | --- |
| `optional_systems/placement_core` | Both formats, checking them, maps, rules, the report. No engine or GPU. |
| `optional_systems/placement` | `PlacementAsset` and `SpaceAsset`, for loading both files in a game. |
| `optional_systems/placement_editor` | The editor plugin: the designer for `.placement` files, and drawing `.space` files. |

A game that does not link `placement` pays nothing for it.

## Filling a space, start to finish

1.  **Start a file.** In the Asset tab, right-click a folder (or use the + button), pick **New Placement**, then a
    starting point: Empty, Even scatter, Clusters, Along lines or Layered. Each is an ordinary `.placement` file.
    Choosing the file opens the designer: the lists on the left, the space in the middle, steps and seeds below, the
    inspector on the right.
2.  **Pick a space to try it on.** **Space** in the toolbar has samples (Empty field, Hills, Connected rooms, Street) and
    the project's `.space` files. A level of your own is best: save it from the game with `space.write()` (see below).
    The file remembers the choice, which changes nothing in the game.
3.  **Add a rule.** **+ Add rule** places a first thing at once. Under *What*, name the things and give them weights;
    under *How many*, set `chance` and `max`; under *Room*, `spacing`. The view follows each slider before the file is
    saved. Rules run from top to bottom, so what matters most should come first: drag to reorder.
4.  **Say where, with maps.** A map is a value from 0 to 1 at every spot. **+ Add map**, pick `near`, choose a `shape` and
    a `range`, and tick *show over the space*. Then in the rule, under *Where*, add the map to `needs` and drag the ends
    of the range over the graph. The bars are how many squares have each value, so a range that catches nothing is plain
    to see. `likes` are softer: drag the peak to the value the rule prefers, and set how much it cares.
5.  **Keep clear.** Under *Room*, `clear` keeps a distance from a named shape, and `apart` from others of the same rule.
    To stand things beside a line, set `at` to `along` it; `clear` from that same shape is then how far beside it they
    stand, and `turn: toward` it makes them face it.
6.  **Build on what is there.** `leaves` leaves a named trace round each thing. A `trace` map reads it, for later rules
    to need or to avoid. `around` gathers smaller things round each one; a piece under **GATHERED** can be shared by
    several rules, and an **AREA** is a set of needs and tags that rules share.
7.  **Ask why.** Choose a rule: the inspector counts from all the squares down to those placed, with what stopped the
    rest. Click a line to see only those squares, or tick **Why** to colour every square by the first thing that stopped
    the rule there. Click a square for one sentence on it, or a placed thing for its score and what each `like` cost.
8.  **Step through it.** **Step** shows the space and its traces as each rule found them.
9.  **Judge it by its worst seed.** The strip shows six; click one to look at it.
10. Save. Undo, redo and unsaved changes are the editor's own; dragging a slider is one step of undo.

From above, scroll to zoom and drag to pan; in 3D, drag to orbit and right-drag to move. F frames the space. Delete,
Ctrl+D, Ctrl+C and Ctrl+V delete, duplicate, copy and paste what is chosen in the lists, also into another file.
Right-click a row for the same, to rename it, or to show one rule alone. Renaming a map, area, gathered piece or thing
renames it everywhere it is used. **THINGS** holds how each thing looks in the preview: a colour, a size and a `.glb`.
A name that nothing supplies is marked with a red **?** and counts as empty.

A `game` map that the space does not hold can be given a stand-in in the inspector: one value, or noise. It is saved with
the file for the preview only, and a game never uses it.

## Drawing a space

A `.space` file opens in the same view with drawing tools: **Move**, **Point**, **Line** and **Area** for named shapes,
**Open** and **Close** for squares, **Tag** and **Untag** for the chosen tag, **Raise** and **Lower** for the height. A
line or an area ends with a double-click or Enter. The inspector has the size, the square's side, and the chosen shape or
tag to rename and delete. **New Space** starts from a sample; **Save as .space** in the placement designer saves the
space it shows.

## Using it in a game

```rust
use placement::{PlacementAsset, Shape, Space};

// 60 by 40 squares of half a unit each: things may go on any of them, until `open` says otherwise
let mut space = Space::new(60, 40, 0.5);
space.origin = [-15.0, -10.0];
for (index, open) in level.floor.iter().enumerate() {
    space.open[index] = *open; // row by row: index = v * width + u
}
space.add_shape(Shape::new("wall").line(&[[-15.0, 0.0], [4.0, 0.0]]));
space.add_shape(Shape::new("lamp").point(2.0, 5.0, 0.0).point(9.0, 5.0, 0.0)); // x, z, radius
space.tag_where("carpet", |[x, _z]| x < 0.0);
space.maps.insert("danger".to_string(), my_values); // for a `game` map with the id `danger`

let placement: Arc<PlacementAsset> = Assets::load_asset(&uid);
let placed = placement.place(&space, seed);
for item in &placed.items {
    spawn(&item.thing, item.position, item.turn, item.scale, &item.data);
}
```

Each `Item` has its `thing`, `rule`, `position` (x, up, z), `turn` in degrees (0 faces +z, 90 faces +x), `scale`, a `seed`
of its own, its `score`, the index of what it was gathered `around`, and the rule's `data`. In a 2D game x and z are the
screen's two directions and up is 0 unless the space has a height.

- **A second file over the first's result:** `place_with(&space, seed, &PlaceOptions { over: Some(&first), ..Default::default() })`
  keeps clear of what is there and can read its traces. The result lists only the new things.
- **A report:** `PlaceOptions { report: true, .. }` fills `placed.reports`: for each rule how many spots each thing
  stopped, what stopped it on each square, and `why(&space, square)` in words.
- **Filling the same space often**, as a tool does: keep a `Filler`. It runs only the rules from the first that changed
  and gives the same result.
- **Opening a real level in the editor:** write `space.write()` to a `.space` file in the project's assets. It reads back
  exactly, with the game's own maps.

The same file, space and seed give the same result on every machine, so a multiplayer game can send the seed alone. A
rule's random choices come from its `id`: adding, editing or moving a rule changes others only where they compete for the
same spot or read its trace. That is why renaming a rule changes its shown `name` and never its `id`.

## An example

```yaml
format: 1
maps:
  - { id: river, type: near, shape: river, range: 6 }
  - { id: steep, type: slope, steepest: 45 }
  - { id: canopy, type: trace, trace: canopy }
rules:
  - id: trees
    things: { oak: 3, birch: 1 }
    needs: { steep: [0, 0.4] }
    clear: { river: 2 }
    spacing: 4
    leaves: { canopy: 3 }
  - id: ferns
    things: { fern: 1 }
    needs: { canopy: [0.3, 1] }
    likes: { river: { at: 1, weight: 0.5 } }
    spacing: 1
    max: 200
```

`optional_systems/placement_core_tests/games` has a file each for a forest, a dungeon, an arena shooter, a town and a 2D
star map.

## How a rule is worked out

1.  Every open square is a spot, or every stretch of the line for `at: { along: shape }`, on both sides of it when the
    rule keeps clear of that shape. The sides of a shape's areas count as lines.
2.  A spot must have the rule's `tags`, be in one of its `areas` and none of its `not_areas`, and meet its `needs`.
3.  Its `likes` give it a score from 0 to 1: for each, 1 less the weight times how far the map is from `at`, multiplied.
4.  It is tried with `chance` times its score.
5.  Those tried go best score first, until `max`: each finds a place in its spot that keeps its `clear`, `spacing` and
    `apart`, or is given up.
6.  The rest of its `group` goes beside it, then what is `around`.
7.  When the rule is done, its `leaves` are added to the traces, for the rules after it.

## Gotchas

- `spacing` is averaged: a tree with 4 and a fern with 1 stand at least 2.5 apart. A trace that ends nearer than that
  reaches no fern. A trace is 1 over the inner half of its spread, and fades to 0 at the edge.
- A gathered thing keeps its `radius` from what it is gathered round, and the usual average from everything else.
- `tags` must all be there; list several `areas` for one or another.
- `apart` does not count within a group.
- Needs, tags and likes are read a square at a time, so smaller squares follow a shape more closely.
- `path: around` goes round the shapes in `blocked_by` only. Closed squares do not block.
- A broken or out of range file or space never panics: it falls back and says what it changed (`PlacementAsset::fixes`,
  `SpaceAsset::fixes`, `Placed::fixes`, and *things were put right* in the designer).
- The editor rewrites the file, so YAML comments are lost; keep notes in `note`.
- A space has at most 4 million squares. In 3D the designer draws up to 6000 things.

## The .placement format

`format: 1`, a `note`, and four lists: `maps`, `areas`, `gathered` and `rules`. Every piece has an `id`. A map also has a
`type`. A rule also has a `name` to show in place of its id, and `on: false` to leave it out. `preview` holds what the
editor alone uses: the `space` last looked at, `stand_ins` for game maps (a value, or `{ noise: size }`), and `things`.

| Map type | What it gives |
| --- | --- |
| `near` | 1 at a named shape, fading with distance |
| `noise` | Smooth random patches |
| `tag` | A set value for each tag |
| `height` | How high the space is |
| `slope` | How steep it is |
| `trace` | What earlier rules left behind |
| `mix` | Other maps combined |
| `game` | A map the game supplies, by this map's id |

<!-- fields: made by placement_core::reference(); `cargo run --release -p placement_core_tests --example reference` prints it -->
### Maps

| Field | On | Default | How it is written | Units | What it does |
| --- | --- | --- | --- | --- | --- |
| `shape` | near | none | a shape | - | The named shape it is near to |
| `range` | near | 5 | 0.01 to 10000 | units | How far from the shape it fades to 0 |
| `blocked_by` | near | none | `[shape, shape]` | - | Shapes that stop it |
| `path` | near | `straight` | `straight`, `around` | - | `straight` stops at what blocks it; `around` goes round it, and fades by the way it went |
| `add` | near | false | `true` or `false` | - | Many sources add up; otherwise the nearest counts |
| `size` | noise | 6 | 0.01 to 10000 | units | How large the patches are |
| `values` | tag | none | `{ tag: number }`, 0 to 1 | - | The value for each tag; the highest where a square has several |
| `other` | tag | 0 | 0 to 1 | - | The value where a square has none of the tags |
| `from` | height | 0 | -10000 to 10000 | units | The height that gives 0 |
| `to` | height | 1 | -10000 to 10000 | units | The height that gives 1 |
| `steepest` | slope | 45 | 1 to 90 | ° | The slope that gives 1 |
| `trace` | trace | none | a trace | - | The trace to read, as named by a rule's `leaves` |
| `maps` | mix | none | `[map, map]` | - | The maps to combine |
| `how` | mix | `lowest` | `lowest`, `highest`, `sum`, `product` | - | How they are combined |
| `curve` | every map | none | `[[0, 0], [1, 1]]`, 0 to 1 | - | Reshapes the value; none leaves it as it is |
| `out` | every map | [0, 1] | `[a, b]`, 0 to 1 | - | What 0 and 1 become; [1, 0] turns the map upside down |
| `stir` | every map | 0 | 0 to 1 | - | Noise mixed in, so edges look natural |
| `note` | every map | none | text | - | The designer's notes. The editor rewrites the file, so YAML comments would be lost |

### Rules

| Field | On | Default | How it is written | Units | What it does |
| --- | --- | --- | --- | --- | --- |
| `things` | rule | none | `{ thing: number }`, 0 to 1000 | - | Names of what it places, each with its weight. Any text: they mean something only to the game |
| `from` | rule | none | a rule | - | Another rule to start from; only what differs is written |
| `note` | rule | none | text | - | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `at` | rule | `anywhere` | `anywhere`, `{ along: shape }` | - | `anywhere`, or `along` the lines of a named shape. A clearance from that same shape sets how far beside the line things stand |
| `needs` | rule | none | `{ map: [low, high] }`, 0 to 1 | - | Never placed where a map is outside its range |
| `likes` | rule | none | `{ map: { at: 1, weight: 0.5 } }`, 0 to 1 | - | The value it prefers of each map, and how much it cares: the further off, the lower the spot's score |
| `tags` | rule | none | `[tag, tag]` | - | Tags a square must have, all of them |
| `not_tags` | rule | none | `[tag, tag]` | - | Tags a square must not have |
| `areas` | rule | none | `[area, area]` | - | Areas it stays in: a square must be in at least one |
| `not_areas` | rule | none | `[area, area]` | - | Areas it keeps out of |
| `chance` | rule | 0.3 | 0 to 1 | - | Chance that a good square is tried, multiplied by the square's score |
| `max` | rule | 50 | whole, 0 to 100000 | - | The most placed, not counting what is gathered round them |
| `max_per` | rule | `space` | `space`, `hundred` | - | `max` counts for the whole `space`, or for each `hundred` open square units |
| `group` | rule | [1, 1] | `[a, b]`, whole, 1 to 100 | - | How many go down together |
| `reseed` | rule | 0 | whole, 0 to 1000000 | - | Reshuffles this rule alone |
| `spacing` | rule | 1.5 | 0 to 10000 | units | Distance from anything placed: the average of the two things' spacings |
| `apart` | rule | 0 | 0 to 10000 | units | Distance from others of the same rule, other than its own group |
| `clear` | rule | none | `{ shape: number }`, 0 to 10000 | units | Distance from each named shape |
| `leaves` | rule | none | `{ trace: number }`, 0 to 10000 | units | Traces it leaves and how far each spreads, for later rules to read through a `trace` map: 1 over the inner half, fading to 0 at the edge |
| `scale` | rule | [1, 1] | `[a, b]`, 0.001 to 1000 | × | Size it stands at |
| `scale_by_fit` | rule | 0 | 0 to 1 | - | How far scale follows how well the spot suits it, and not chance |
| `lift` | rule | [0, 0] | `[a, b]`, -10000 to 10000 | units | Height above the space |
| `turn` | rule | `any` | `any`, `down_slope`, `{ toward: shape }`, `{ away: shape }` | - | `any`, `toward` or `away` from a named shape, or `down_slope` |
| `turn_vary` | rule | 0 | 0 to 180 | ° | How far it strays from that, either way |
| `around` | rule | none | a list of gathered pieces' ids, or their fields | - | Smaller things gathered round each one: pieces the file names under `gathered`, or the rule's own |
| `data` | rule | none | `{ name: value }` | - | Any names and values, handed to the game untouched |

### Areas

| Field | On | Default | How it is written | Units | What it does |
| --- | --- | --- | --- | --- | --- |
| `note` | area | none | text | - | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `needs` | area | none | `{ map: [low, high] }`, 0 to 1 | - | Never placed where a map is outside its range |
| `tags` | area | none | `[tag, tag]` | - | Tags a square must have, all of them |
| `not_tags` | area | none | `[tag, tag]` | - | Tags a square must not have |

### Gathered pieces

| Field | On | Default | How it is written | Units | What it does |
| --- | --- | --- | --- | --- | --- |
| `things` | gathered | none | `{ thing: number }`, 0 to 1000 | - | Names of what it places, each with its weight. Any text: they mean something only to the game |
| `note` | gathered | none | text | - | The designer's notes. The editor rewrites the file, so YAML comments would be lost |
| `needs` | gathered | none | `{ map: [low, high] }`, 0 to 1 | - | Never placed where a map is outside its range |
| `count` | gathered | [2, 5] | `[a, b]`, whole, 0 to 200 | - | How many are gathered round each one |
| `spacing` | gathered | 0.5 | 0 to 10000 | units | Distance from anything placed but what it is gathered round: the average of the two things' spacings |
| `radius` | gathered | [0.5, 2] | `[a, b]`, 0 to 10000 | units | Distance from what it is gathered round |
| `clear` | gathered | none | `{ shape: number }`, 0 to 10000 | units | Distance from each named shape |
| `scale` | gathered | [1, 1] | `[a, b]`, 0.001 to 1000 | × | Size it stands at |

### Preview looks of things

| Field | On | Default | How it is written | Units | What it does |
| --- | --- | --- | --- | --- | --- |
| `colour` | thing | none | `"6e5444"` | - | Colour in the editor's preview; picked from the name when left out |
| `size` | thing | 1 | 0.01 to 1000 | units | How wide it is at scale 1 in the preview |
| `model` | thing | none | a path in assets | - | A `.glb` to show in the 3D preview |

<!-- end of fields -->

## The .space format

`format: 1`, `width` and `depth` in squares, `square` (a square's side), `origin` (the corner of the first), and:

| Field | How it is written |
| --- | --- |
| `open` | A line of `#` (open) and `.` (closed) for each row; all are open without it |
| `height` | A line of numbers for each row |
| `tags` | For each tag, lines of `#` and `.` |
| `shapes` | For each name, `points` (`"x z radius"`), `lines` and `areas` (lists of `"x z"` corners) |
| `maps` | For each of the game's maps, a line of numbers from 0 to 1 for each row |

```yaml
format: 1
width: 6
depth: 3
square: 1
open: ["######", "###..#", "######"]
tags:
  wet: ["##....", "#.....", "......"]
shapes:
  lamp: { points: ["1.5 1.5 0"] }
  wall: { lines: [["0 0", "6 0"], ["6 0", "6 3"]] }
```
