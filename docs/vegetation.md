# Vegetation and wind

A third built-in shader, **vegetation**, beside lit and unlit (f-nfsv). It is for what is thin, moves, is seen from both sides
and lets light through: leaves, blades, petals, and the bark that sways with them. [Plants](plants.md) and
[covers](covers.md) use it for everything they draw, and a game can use it for its own meshes.

It stands in the same light as the lit shader: `lit_common.wgsl` holds the lights, their falloff, the shadows, the ambient
light and the world's curvature, and `Shaders` joins it in front of both. What only vegetation does is in `vegetation.wgsl`,
and the wind is in `wind.wgsl`, for anything else that is to sway later.

## The wind

`SysRecordWind` holds the scene's one wind. It is read from each seat every frame, so a write shows on the next one, and
every field can be overridden by name.

| Field | Default | What it does |
| --- | --- | --- |
| `direction` | 60 | The way it blows, in degrees: 0 is toward +z and 90 toward +x |
| `strength` | 0.3 | 0 is exactly still, 0.3 a breeze, 1 a storm |
| `speed` | 4 | How fast gusts travel over the world, in metres a second |
| `gust_size` | 9 | How far apart gusts are, in metres |
| `gust_strength` | 0.6 | How much of the strength comes in gusts: 0 is an even push, 1 is still between them |

```rust
ledger.write::<SysRecordWind>(|x| x.settings.strength = 0.7);
```

It blows by the game's clock (`SysRecordTime::scaled_time`), so it stands still when that does. Changing it while it blows
carries on from where the gusts are. It moves only what is drawn: shadows, picking and the simulation see everything at rest.

## A material of a game's own

```rust
let shader = Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_VEGETATION);
let mut material = Material::new("banana leaf", shader, false);
material.set_texture_with_label(Some(picture), "diffuse");
material.set_vegetation(&[VegetationSettings { through: 0.7, sheen: 0.4, ..Default::default() }]);
material.cutout_shadows = true; // so its shadow follows its picture
material.finalize();
```

| `VegetationSettings` | Range | Default | What it does |
| --- | --- | --- | --- |
| `through` | 0 to 1 | 0.5 | How much light passes through, from the sun and from lamps. 0 for bark. Nothing glows in full shadow |
| `through_tint` | colour | white | Tints that light, over the leaf's own colour |
| `wrap` | 0 to 1 | 0.4 | How far light wraps round. It is spread and not added, so the whole is no brighter |
| `sheen` | 0 to 1 | 0 | A soft highlight, never on the side away from the light |
| `inner_dark` | 0 to 1 | 0.5 | How strongly the vertices' `inner` darkens the ambient light alone |
| `shade_from` | metres, 0 and up | 0 | Nothing nearer than this toward a light, the sun or a lamp, shades it |
| `variation` | 0 to 1 | 0 | How far its colour drifts across the world |
| `variation_size` | metres | 6 | How wide the patches of that drift are |
| `wind` | 0 to 2 | 1 | Scales the scene's wind |
| `stiffness` | 0 to 1 | 0.5 | What is stiff answers a gust less and slower |
| `soft_normals` | 0 to 1 | 0 | How far the normals stand for a whole crown or the ground. The more, the less a back face turns its normal to the viewer |
| `two_sided` | on, off | on | Off shows nothing from behind |

`VegetationSettings::plain()` has all of it off: a front face then looks as the lit shader draws it, without its highlight.

Up to 32 of them go in one material, and each vertex names its own by `layer`, so a mesh with several kinds of leaf is still
one draw.

## The vertex layout

Everything the vegetation shader draws has this one layout. `VegetationVertex::vertex()` packs it into the engine's
`Vertex`, and `VegetationVertex::read` gives it back; write one of those and not the packed numbers.

| Field | Packed in | What it is |
| --- | --- | --- |
| `lean` | colour x | 0 to 1: how far it leans with the whole. For a blade that keeps its length, how far along it is |
| `branch` | colour y, bits 0 to 11 | 0 to 1: how far it swings with its branch |
| `flutter` | colour y, bits 12 to 23 | 0 to 1: how far it trembles, metres from its leaf's foot times how much |
| `phase` | colour z, bits 0 to 7 | 0 to 1: the time its branch or blade keeps |
| `inner` | colour z, bits 8 to 15 | 0 to 1: how deep in a crown or among grass it is |
| `layer` | colour z, bits 16 to 23 | Which `VegetationSettings` it takes |
| `root` | second uv, and colour w for its height | Where it is rooted, in the mesh's own space |

*   **What touches must agree.** Two corners that meet need the same `lean`, `branch` and `phase`, or wind opens a gap.
*   **Nothing in it, nothing moves.** A mesh whose colours and second uv are 0 stands still and is not darkened. The engine's
    primitives and many `.glb` files have white there: give those a material with `wind: 0.0`, or weights of their own.
*   The mesh is drawn without leaving out backs, so make each leaf once.

## Fading between detail levels

`DrawCall::fade` draws part of a mesh, as a pattern of pixels and with nothing see-through. 1, the default, is all of it. A
level going out takes `1 - share`, and the one coming in `-share`: between them they cover each pixel once.
`PlantModel::draw_calls_from` does this over the plant's `level_fade` metres. Only the vegetation shader reads it.

## Shadows and culling

Shadow maps are drawn of the mesh at rest, so they are kept from frame to frame while everything sways, and shadows are
looked up where a corner rests, so they do not crawl over it. A plant's own shadow therefore stands still.

`shade_from` keeps a crown from shading itself, leaf by leaf, while it still casts its whole shadow on everything else: only
the lookup moves, so shadow maps are the same with it. It is in metres of the world, whatever the draw call's matrix scales
by (a `.plant` file's is scaled with the plant). It leaves out all that is that near, a wall as much as a leaf, and never
the last tenth of the way to a lamp. The sun's map is only so exact: count on a quarter of a metre either way. Covers have no field for it: theirs is 0.

A plant sets it with `shade_from` on a layer. `contrast`, on its `cluster` layers, is not the shader's: it is how far the
leaves painted into a bunch's picture differ, which no lighting can take out ([plants](plants.md#light-and-wind)).

Culling lets each vegetation mesh's box out by as far as any wind could move it (`Mesh::sway_reach`).

## Gotchas

*   Textures have no mip levels, so thin leaves and blades sparkle far off, and more so in a wind. At a low resolution keep
    a cover's `min_pixels` at 1 or more.
*   The models a plant hangs (`mesh` layers) and piles are drawn as they were: they do not sway.
*   The wind's limits are in `wind.wgsl` (`SWAY_*`) and again in `vegetation_vertex.rs`, for culling: change both.
