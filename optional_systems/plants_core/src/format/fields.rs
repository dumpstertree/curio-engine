//! Every field of the `.plant` format, in the order the inspector and the docs show them.
use crate::FieldDefault::{Curve as Cv, NoColour, NoNumber, Number as N, Numbers, Pair as P2, Pairs as Ps, Text as T, Toggle as B, Value as V};
use crate::FieldKind::{Along, Choice, ChoiceOrPicture, Curve, Model, Number, OptionalColour, OptionalNumber, Pair, Pairs, Placed, Ranged, Seeds, Text, Toggle, Vector, Whole};
use crate::{Field, LayerType};

const TRUNK: u16 = 1 << LayerType::Trunk as u16;
const BRANCH: u16 = 1 << LayerType::Branch as u16;
const ROOT: u16 = 1 << LayerType::Root as u16;
const LEAF: u16 = 1 << LayerType::Leaf as u16;
const CLUSTER: u16 = 1 << LayerType::Cluster as u16;
const FROND: u16 = 1 << LayerType::Frond as u16;
const BLOOM: u16 = 1 << LayerType::Bloom as u16;
const CLIMBER: u16 = 1 << LayerType::Climber as u16;
const MESH: u16 = 1 << LayerType::Mesh as u16;
const STEMS: u16 = TRUNK | BRANCH | ROOT | FROND | CLIMBER;
const CHILDREN: u16 = BRANCH | ROOT | LEAF | CLUSTER | FROND | BLOOM | MESH;
const FOLIAGE: u16 = LEAF | CLUSTER | FROND | BLOOM;
const PLANT: u16 = 0;

macro_rules! field {
    ($name:expr, $group:expr, $kind:expr, $default:expr, $min:expr, $max:expr, $unit:expr, $applies:expr, $help:expr) => {
        Field {
            name: $name,
            group: $group,
            kind: $kind,
            default: $default,
            min: $min,
            max: $max,
            unit: $unit,
            help: $help,
            applies: $applies,
        }
    };
}

const TAPER: &[[f32; 2]] = &[[0.0, 1.0], [1.0, 0.1]];
const SINK: &[[f32; 2]] = &[[0.0, 0.0], [1.0, 1.0]];
const DRAWN: &[[f32; 2]] = &[[0.0, 0.4], [0.5, 1.0], [1.0, 0.3]];

pub const FIELDS: &[Field] = &[
    // the plant
    field!("format", "Plant", Whole, N(1.0), 1.0, 1.0, "", PLANT, "File format version, so old plants can be upgraded"),
    field!("name", "Plant", Text, T(""), 0.0, 0.0, "", PLANT, "Shown in the editor; the file name when empty"),
    field!("note", "Plant", Text, T(""), 0.0, 0.0, "", PLANT, "The designer's notes. The editor rewrites the file, so YAML comments would be lost"),
    field!("scale", "Plant", Ranged, V(1.0, 0.15, &[]), 0.01, 100.0, "×", PLANT, "Size of the whole plant"),
    field!("seeds", "Plant", Seeds, Numbers(&[1.0, 2.0, 3.0, 4.0]), 0.0, 1e9, "", PLANT, "Seeds the designer approved. A game can use only these, or any seed"),
    field!("sun", "Plant", Vector(3), Numbers(&[0.2, 1.0, 0.3]), -1.0, 1.0, "", PLANT, "Direction leaves and stems turn to, unless the game gives its own"),
    field!("max_triangles", "Plant", Whole, N(6000.0), 10.0, 1e7, "triangles", PLANT, "Budget for the full detail plant. The editor warns above it"),
    // where a layer grows
    field!("count_by", "Where it grows", Choice(&["total", "per_metre"]), T("total"), 0.0, 0.0, "", CHILDREN, "`total` on each parent, or `per_metre` of parent"),
    field!("count", "Where it grows", Placed, V(8.0, 0.0, &[]), 0.0, 500.0, "", CHILDREN, "How many; the curve thins them out over the parent"),
    field!("from", "Where it grows", Number, N(0.3), 0.0, 1.0, "share", CHILDREN, "Where on the parent they start, 0 its base"),
    field!("to", "Where it grows", Number, N(1.0), 0.0, 1.0, "share", CHILDREN, "Where on the parent they end, 1 its tip"),
    field!("arrange", "Where it grows", Choice(&["spiral", "alternate", "opposite", "whorl", "random"]), T("spiral"), 0.0, 0.0, "", CHILDREN, "How they are set round the parent"),
    field!("per_whorl", "Where it grows", Whole, N(3.0), 1.0, 12.0, "", CHILDREN, "How many in each ring, for `whorl`"),
    field!("roll", "Where it grows", Ranged, V(137.5, 0.0, &[]), -360.0, 360.0, "°", CHILDREN, "Turn round the parent from one to the next"),
    field!("side", "Where it grows", Number, N(0.0), -1.0, 1.0, "", CHILDREN, "-1 only under the parent, 1 only on top, 0 all round"),
    field!("chance", "Where it grows", Placed, V(1.0, 0.0, &[]), 0.0, 1.0, "share", CHILDREN, "Chance that each one grows"),
    field!("at_tip", "Where it grows", Toggle, B(false), 0.0, 0.0, "", CHILDREN, "Also grow one at the parent's very end"),
    field!("reseed", "Where it grows", Whole, N(0.0), 0.0, 1e6, "", CHILDREN | TRUNK | CLIMBER, "Reshuffles this layer alone"),
    // stem shape
    field!("stems", "Shape", Ranged, V(1.0, 0.0, &[]), 1.0, 12.0, "", TRUNK, "How many rise from the ground"),
    field!("spread", "Shape", Ranged, V(0.2, 0.0, &[]), 0.0, 20.0, "m", TRUNK, "How far apart they stand"),
    field!("length_by", "Shape", Choice(&["metres", "parent"]), T("metres"), 0.0, 0.0, "", BRANCH | ROOT | FROND, "`metres`, or `parent` for a share of the parent's length"),
    field!("length", "Shape", Placed, V(4.0, 0.0, &[]), 0.0, 100.0, "m", STEMS, "How long (a share of the parent with `length_by: parent`)"),
    field!("angle", "Shape", Placed, V(55.0, 0.0, &[]), 0.0, 180.0, "°", BRANCH | ROOT | FROND, "Angle away from the parent where it leaves it"),
    field!("width", "Shape", Placed, V(0.3, 0.0, &[]), 0.001, 10.0, "m", STEMS, "Thickness at its base. Never thicker than the parent at that point"),
    field!("taper", "Shape", Along, V(1.0, 0.0, TAPER), 0.0, 4.0, "×", STEMS, "Thickness along it"),
    field!("bend", "Shape", Along, V(0.0, 0.0, &[]), -360.0, 360.0, "°", STEMS, "A steady curve along its length"),
    field!("gravity", "Shape", Along, V(0.0, 0.0, &[]), -4.0, 4.0, "", STEMS, "Above 0 droops, below 0 reaches up"),
    field!("to_light", "Shape", Along, V(0.2, 0.0, &[]), -2.0, 4.0, "", STEMS, "How far it turns to the sun"),
    field!("wander", "Shape", Along, V(0.15, 0.0, &[]), 0.0, 4.0, "", STEMS, "How much it strays from side to side"),
    field!("wander_size", "Shape", Number, N(1.0), 0.01, 100.0, "m", STEMS, "Length of one stray: small is gnarled, large is a lazy curve"),
    field!("kink", "Shape", Ranged, V(0.0, 0.0, &[]), 0.0, 90.0, "°", STEMS, "A sharp change of direction at each segment, for angular trees"),
    field!("twist", "Shape", Along, V(0.0, 0.0, &[]), -360.0, 360.0, "°/m", STEMS, "Turns the bark and side branches round the stem"),
    // forks and breaks
    field!("fork_chance", "Forks, breaks", Placed, V(0.0, 0.0, &[]), 0.0, 1.0, "share", STEMS, "Chance that a stem splits in two"),
    field!("fork_from", "Forks, breaks", Number, N(0.4), 0.0, 1.0, "share", STEMS, "Nearest its base that a fork may come"),
    field!("fork_angle", "Forks, breaks", Ranged, V(35.0, 0.0, &[]), 0.0, 120.0, "°", STEMS, "Angle between the two"),
    field!("fork_levels", "Forks, breaks", Whole, N(1.0), 0.0, 4.0, "", STEMS, "How many times it may split again"),
    field!("break_chance", "Forks, breaks", Placed, V(0.0, 0.0, &[]), 0.0, 1.0, "share", STEMS, "Chance that it is a snapped stub"),
    field!("break_at", "Forks, breaks", Ranged, V(0.4, 0.0, &[]), 0.0, 1.0, "share", STEMS, "Where along it, 0 to 1"),
    field!("break_rough", "Forks, breaks", Number, N(0.5), 0.0, 1.0, "", STEMS, "How jagged the end is"),
    // surface
    field!("sides", "Surface", Whole, N(6.0), 3.0, 16.0, "", STEMS, "Sides at the base"),
    field!("segments", "Surface", Whole, N(6.0), 1.0, 32.0, "", STEMS, "Cuts along its length"),
    field!("flare", "Surface", Number, N(0.0), 0.0, 4.0, "×", TRUNK | CLIMBER, "How far the foot of the trunk swells"),
    field!("flare_height", "Surface", Number, N(0.4), 0.0, 10.0, "m", TRUNK | CLIMBER, "How high the swelling reaches"),
    field!("flare_lobes", "Surface", Whole, N(5.0), 0.0, 12.0, "", TRUNK | CLIMBER, "Buttress ridges round the foot"),
    field!("join", "Surface", Number, N(0.5), 0.0, 2.0, "", BRANCH | ROOT | FROND, "How smoothly it swells into its parent, so branches do not look stuck on"),
    field!("lumps", "Surface", Along, V(0.0, 0.0, &[]), 0.0, 2.0, "", STEMS, "Lumps in the surface"),
    field!("lump_size", "Surface", Number, N(0.4), 0.01, 10.0, "m", STEMS, "Size of one lump"),
    field!("knots", "Surface", Ranged, V(0.0, 0.0, &[]), 0.0, 20.0, "per m", STEMS, "Knots per metre"),
    field!("flat_shaded", "Surface", Toggle, B(false), 0.0, 0.0, "", STEMS, "Hard facets for a low poly look"),
    // roots
    field!("hug_ground", "Roots", Number, N(1.0), 0.0, 1.0, "share", ROOT, "How closely it follows the ground"),
    field!("sink", "Roots", Along, V(1.0, 0.0, SINK), 0.0, 1.0, "share", ROOT, "How deep it is buried along its length"),
    field!("arch", "Roots", Ranged, V(0.0, 0.0, &[]), 0.0, 10.0, "m", ROOT, "How far it rises over the ground first, as a mangrove's does"),
    // climbers
    field!("climb", "Climbing", Along, V(0.35, 0.0, &[]), -1.0, 1.0, "", CLIMBER, "How strongly it heads upward. 0 spreads every way, below 0 trails down"),
    field!("reach", "Climbing", Ranged, V(4.0, 0.0, &[]), 0.1, 100.0, "m", CLIMBER, "Farthest it gets from its root"),
    field!("shoots", "Climbing", Placed, V(1.5, 0.0, &[]), 0.0, 20.0, "per m", CLIMBER, "Side shoots"),
    field!("shoot_angle", "Climbing", Ranged, V(35.0, 0.0, &[]), 0.0, 90.0, "°", CLIMBER, "Angle a shoot leaves at"),
    field!("shoot_levels", "Climbing", Whole, N(3.0), 0.0, 6.0, "", CLIMBER, "How many times shoots grow shoots"),
    field!("cling", "Climbing", Number, N(0.15), 0.0, 2.0, "m", CLIMBER, "How far it stands off the surface, so rough stone does not poke through"),
    field!("corners", "Climbing", Toggle, B(true), 0.0, 0.0, "", CLIMBER, "It carries on round corners onto the next surface"),
    field!("floor_reach", "Climbing", Number, N(0.6), 0.0, 100.0, "m", CLIMBER, "How far it creeps out over a floor"),
    field!("ceiling_reach", "Climbing", Number, N(0.9), 0.0, 100.0, "m", CLIMBER, "How far it creeps out over a ceiling"),
    field!("cover", "Climbing", Number, N(0.5), 0.0, 1.0, "share", CLIMBER, "How far it fills bare patches instead of crossing itself"),
    field!("hang", "Climbing", Ranged, V(0.0, 0.0, &[]), 0.0, 1.0, "share", CLIMBER, "Chance that a stem past an edge hangs free, as a vine, and does not stop there"),
    // leaves
    field!("size", "Leaf", Placed, V(0.3, 0.0, &[]), 0.005, 20.0, "m", LEAF, "Base to tip"),
    field!("wide", "Leaf", Ranged, V(0.6, 0.0, &[]), 0.02, 4.0, "share", LEAF, "Width as a share of its length"),
    field!("outline", "Leaf", ChoiceOrPicture(&["oval", "round", "spear", "heart", "needle", "lobed"]), T("oval"), 0.0, 0.0, "", LEAF, "Its shape, or a picture of the artist's"),
    field!("widest", "Leaf", Number, N(0.45), 0.05, 0.95, "share", LEAF, "Where along it is widest"),
    field!("fold", "Leaf", Ranged, V(0.15, 0.0, &[]), 0.0, 1.0, "", LEAF, "Fold along its middle"),
    field!("curl", "Leaf", Ranged, V(0.1, 0.0, &[]), -1.0, 1.0, "", LEAF, "How far its tip curls back"),
    field!("stalk", "Leaf", Ranged, V(0.03, 0.0, &[]), 0.0, 2.0, "m", LEAF, "Length of its stalk"),
    field!("angle", "Leaf", Placed, V(50.0, 0.0, &[]), 0.0, 180.0, "°", LEAF | CLUSTER | BLOOM | MESH, "Angle from its twig"),
    field!("to_light", "Leaf", Ranged, V(0.5, 0.0, &[]), 0.0, 1.0, "share", LEAF | CLUSTER | BLOOM, "How far its face turns to the sun"),
    field!("droop", "Leaf", Ranged, V(0.2, 0.0, &[]), 0.0, 1.0, "share", LEAF | CLUSTER, "How far it hangs"),
    field!("two_sided", "Leaf", Toggle, B(true), 0.0, 0.0, "", FOLIAGE, "Drawn from behind too. A `cross` always is"),
    // light through and round it
    field!("through", "Light", Number, N(0.5), 0.0, 1.0, "share", FOLIAGE, "How much light passes through it, so it glows with the light behind it"),
    field!("through_tint", "Light", OptionalColour, NoColour, 0.0, 0.0, "", FOLIAGE, "Tints that light, over the leaf's own colour"),
    field!("wrap", "Light", Number, N(0.4), 0.0, 1.0, "share", FOLIAGE, "How far light wraps round it. 0 cuts off hard, as on stone"),
    field!("sheen", "Light", Number, N(0.0), 0.0, 1.0, "share", FOLIAGE, "A soft highlight, for waxy or wet leaves"),
    field!(
        "inner_dark",
        "Light",
        Number,
        N(0.5),
        0.0,
        1.0,
        "share",
        FOLIAGE,
        "How much darker it is in the shade deep in the crown. The sun's own light is left alone, unlike with `leaf.inside_dark`"
    ),
    field!(
        "shade_from",
        "Light",
        Number,
        N(0.0),
        0.0,
        20.0,
        "m",
        FOLIAGE,
        "Nothing nearer than this toward the light shades it. As far as a crown is wide, its leaves are lit as one mass and it still shades the ground. Seen only in a game: the designer draws no shadows"
    ),
    // clusters
    field!(
        "form",
        "Cluster",
        Choice(&["card", "cross", "dome", "facets"]),
        T("cross"),
        0.0,
        0.0,
        "",
        CLUSTER,
        "`card`, `cross` (crossed cards), `dome` (a bent shell) or `facets` (a low poly clump with no picture)"
    ),
    field!("size", "Cluster", Placed, V(1.2, 0.0, &[]), 0.01, 20.0, "m", CLUSTER, "Across"),
    field!("picture", "Cluster", ChoiceOrPicture(&["made"]), T("made"), 0.0, 0.0, "", CLUSTER, "`made` from this plant's own leaves, or a texture of the artist's"),
    field!("leaves", "Cluster", Whole, N(24.0), 1.0, 200.0, "", CLUSTER, "How many leaves the made picture shows"),
    field!("contrast", "Cluster", Number, N(1.0), 0.0, 1.0, "", CLUSTER, "How far leaves in the made picture differ in light. 0 is one flat colour"),
    field!("pixels", "Cluster", Whole, N(64.0), 16.0, 256.0, "px", CLUSTER, "Size of the made picture"),
    field!("cards", "Cluster", Whole, N(2.0), 2.0, 3.0, "", CLUSTER, "Cards in a `cross`"),
    field!("bulge", "Cluster", Ranged, V(0.3, 0.0, &[]), 0.0, 1.0, "", CLUSTER, "How rounded it is"),
    field!("trim", "Cluster", Number, N(0.8), 0.0, 1.0, "", CLUSTER, "How closely the card is cut round its picture. Closer costs more triangles but gives better shadows"),
    // fronds
    field!("blade", "Frond", Choice(&["feather", "whole"]), T("feather"), 0.0, 0.0, "", FROND, "`feather` (leaflets in pairs) or `whole` (one blade)"),
    field!("leaflets", "Frond", Whole, N(14.0), 1.0, 100.0, "pairs", FROND, "Pairs, for `feather`"),
    field!("leaflet_size", "Frond", Along, V(0.3, 0.0, &[]), 0.005, 10.0, "m", FROND, "Their length along the frond"),
    field!("leaflet_wide", "Frond", Number, N(0.2), 0.02, 2.0, "share", FROND, "Width as a share of length"),
    field!("blade_width", "Frond", Along, V(0.3, 0.0, &[]), 0.005, 10.0, "m", FROND, "Width of a `whole` blade"),
    field!("split", "Frond", Number, N(0.0), 0.0, 1.0, "share", FROND, "How torn a `whole` blade is, as a banana leaf's"),
    // blooms and meshes
    field!("form", "Bloom", Choice(&["flower", "ball", "cone", "bell", "catkin"]), T("flower"), 0.0, 0.0, "", BLOOM, "Flowers, fruit, cones, bells or catkins"),
    field!("size", "Bloom", Placed, V(0.12, 0.0, &[]), 0.005, 10.0, "m", BLOOM, "Across"),
    field!("petals", "Bloom", Whole, N(5.0), 1.0, 32.0, "", BLOOM, "For `flower` and `bell`"),
    field!("petal_wide", "Bloom", Number, N(0.7), 0.05, 2.0, "share", BLOOM, "For `flower` and `bell`"),
    field!("cup", "Bloom", Number, N(0.2), 0.0, 1.0, "", BLOOM, "How far the petals cup, for `flower` and `bell`"),
    field!("colours", "Bloom", Pairs, Ps(&[["f4f0e8", "f8d0dc"]]), 0.0, 0.0, "", BLOOM, "Each plant picks one pair: middle to edge"),
    field!("heart", "Bloom", Pair, P2("e8c040", "c09020"), 0.0, 0.0, "", BLOOM, "Colours of its middle"),
    field!("model", "Mesh", Model, T(""), 0.0, 0.0, "", MESH, "The `.glb` hung there"),
    field!("model_scale", "Mesh", Ranged, V(1.0, 0.0, &[]), 0.001, 100.0, "×", MESH, "Its size"),
    field!("upright", "Bloom", Number, N(0.0), 0.0, 1.0, "share", BLOOM | MESH, "0 follows its stem, 1 always hangs straight"),
    // the crown
    field!(
        "crown.outline",
        "Crown",
        Choice(&["none", "round", "egg", "cone", "column", "umbrella", "weeping", "windswept", "drawn"]),
        T("none"),
        0.0,
        0.0,
        "",
        PLANT,
        "The outline the whole tree is shaped to"
    ),
    field!("crown.drawn", "Crown", Curve, Cv(DRAWN), 0.0, 4.0, "share", PLANT, "For `drawn`: the crown's width over its height"),
    field!("crown.height", "Crown", Ranged, V(5.0, 0.0, &[]), 0.1, 100.0, "m", PLANT, "Height of the crown"),
    field!("crown.width", "Crown", Ranged, V(4.0, 0.0, &[]), 0.1, 100.0, "m", PLANT, "Width of the crown"),
    field!("crown.base", "Crown", Ranged, V(2.0, 0.0, &[]), 0.0, 100.0, "m", PLANT, "Height of its underside"),
    field!("crown.lean", "Crown", Vector(2), Numbers(&[0.0, 0.0]), -50.0, 50.0, "m", PLANT, "Metres its middle is pushed off the trunk"),
    field!("crown.how", "Crown", Choice(&["shorten", "cut", "bend"]), T("shorten"), 0.0, 0.0, "", PLANT, "`shorten` stems to fit, `cut` them at the edge, or `bend` them inward"),
    field!("crown.strength", "Crown", Number, N(0.7), 0.0, 1.0, "share", PLANT, "0 ignores the outline, 1 fits it exactly"),
    field!("crown.hollow", "Crown", Number, N(0.4), 0.0, 1.0, "share", PLANT, "Share of the inside left without leaves. Saves triangles and lets light through"),
    field!("crown.gaps", "Crown", Number, N(0.2), 0.0, 1.0, "share", PLANT, "How much the leaves break into separate masses with sky between"),
    // age and state
    field!("age", "Age and state", Number, N(1.0), 0.0, 1.0, "share", PLANT, "0 a sapling, 1 full grown. It grows trunk, boughs, twigs, then leaves"),
    field!("leafiness", "Age and state", Number, N(1.0), 0.0, 1.0, "share", PLANT, "Share of leaves kept. 0 is bare"),
    field!("health", "Age and state", Number, N(1.0), 0.0, 1.0, "share", PLANT, "Lower gives fewer leaves, more snapped branches and dry colours"),
    field!("season", "Age and state", Number, N(0.0), 0.0, 1.0, "share", PLANT, "Blend from the first set of leaf colours to the second"),
    field!("moss", "Age and state", Number, N(0.0), 0.0, 1.0, "share", PLANT, "Moss on the bark, on `bark.moss_side`"),
    // colour, bark and shading
    field!("bark.style", "Colours", ChoiceOrPicture(&["plain", "ridged", "plates", "rings", "peeling"]), T("plain"), 0.0, 0.0, "", PLANT, "The bark's pattern, or a texture"),
    field!("bark.colours", "Colours", Pair, P2("3a2a20", "6e5444"), 0.0, 0.0, "", PLANT, "Dark cracks to pale ridges"),
    field!("bark.tip_colours", "Colours", Pair, P2("4a3a2c", "7a6450"), 0.0, 0.0, "", PLANT, "The same on the thinnest twigs"),
    field!("bark.scale", "Colours", Number, N(0.5), 0.01, 20.0, "m", PLANT, "Size of the pattern"),
    field!("bark.contrast", "Colours", Number, N(0.5), 0.0, 1.0, "share", PLANT, "Strength of the pattern"),
    field!("bark.moss", "Colours", Pair, P2("3c5a28", "6a8a3c"), 0.0, 0.0, "", PLANT, "Moss colours"),
    field!("bark.moss_side", "Colours", Choice(&["north", "south", "east", "west", "up"]), T("north"), 0.0, 0.0, "", PLANT, "The side moss grows on; north is -z"),
    field!("leaf.colours", "Colours", Pairs, Ps(&[["2e5a24", "5a8a34"]]), 0.0, 0.0, "", PLANT, "Each leaf picks one pair: base to tip"),
    field!("leaf.season_colours", "Colours", Pairs, Ps(&[["a0522d", "e0a040"]]), 0.0, 0.0, "", PLANT, "The second set, for `season`"),
    field!("leaf.vary", "Colours", Number, N(0.1), 0.0, 1.0, "share", PLANT, "How far each leaf's shade strays"),
    field!("leaf.inside_dark", "Colours", Number, N(0.4), 0.0, 1.0, "share", PLANT, "How much darker leaves deep in the crown are"),
    field!("leaf.top_light", "Colours", Number, N(0.2), 0.0, 1.0, "share", PLANT, "How much paler the top of the crown is"),
    field!("leaf.soft_light", "Colours", Number, N(0.7), 0.0, 1.0, "share", PLANT, "How far leaves are lit as one rounded crown instead of one by one. This stops a crown looking spiky"),
    field!("ground_colour", "Colours", OptionalColour, NoColour, 0.0, 0.0, "", PLANT, "Colour the foot fades into"),
    field!("ground_blend", "Colours", Number, N(0.4), 0.0, 10.0, "m", PLANT, "Over what height the foot fades"),
    field!("bark.sheen", "Colours", Number, N(0.0), 0.0, 1.0, "share", PLANT, "A soft highlight, for wet or smooth bark"),
    field!("variation", "Colours", Number, N(0.0), 0.0, 1.0, "share", PLANT, "How far its colour drifts with where it stands, so a wood is not one green"),
    field!("variation_size", "Colours", Number, N(6.0), 0.1, 1000.0, "m", PLANT, "How wide the patches of that drift are"),
    field!("tint", "Colours", OptionalColour, NoColour, 0.0, 0.0, "", PLANT, "A colour the game leans the leaves to"),
    field!("tint_amount", "Colours", Number, N(0.0), 0.0, 1.0, "share", PLANT, "How far leaves lean to `tint`"),
    // wind
    field!("sway", "Wind", Number, N(0.3), 0.0, 1.0, "", PLANT, "How far the whole tree leans"),
    field!("branch_sway", "Wind", Along, V(0.4, 0.0, &[]), 0.0, 1.0, "", PLANT, "How far each branch moves, along its length"),
    field!("flutter", "Wind", Number, N(0.3), 0.0, 1.0, "", PLANT, "How much single leaves tremble, more the larger they are"),
    field!("stiff", "Wind", Number, N(0.5), 0.0, 1.0, "", PLANT, "How hard it is to move: stiffer answers a gust less and slower"),
    field!("wind", "Wind", Number, N(1.0), 0.0, 2.0, "×", PLANT, "Scales the scene's wind for the whole plant, so bark and leaves stay together"),
    // detail
    field!("level_fade", "Detail levels", Number, N(1.5), 0.0, 100.0, "m", PLANT, "Over how many metres one level fades into the next. 0 switches at once"),
    field!("flat_from", "Detail levels", OptionalNumber, NoNumber, 0.0, 10000.0, "m", PLANT, "Distance past which it is a flat picture"),
];

/// The fields a layer of `layer` takes, or the plant's own for None.
pub fn fields_of(layer: Option<LayerType>) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |x| x.takes(layer))
}

/// The field `name` of a layer of `layer`, or of the plant for None.
pub fn field(name: &str, layer: Option<LayerType>) -> Option<&'static Field> {
    fields_of(layer).find(|x| x.name == name)
}
