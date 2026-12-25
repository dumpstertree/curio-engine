-->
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
