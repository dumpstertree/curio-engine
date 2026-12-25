//! Every field of the `.cover` format, in the order the inspector and the docs show them.
use crate::FieldDefault::{Curve as Cv, NoColour, NoSpans, NoWeights, Number as N, Numbers, Pair as P2, Pairs as Ps, Text as T, Toggle as B, Value as V};
use crate::FieldKind::{ChoiceOrPath, Clear, Curve, Following, Likes, Models, Needs, Number, OptionalColour, Pair, Pairs, Pattern, Seeds, Text, Toggle, Varying, Whole};
use crate::{ElementType, Field, FieldDefault, FieldKind, Owner};

const COVER: u16 = Owner::Cover.bit();
const PATTERN: u16 = Owner::Pattern.bit();
const STRAND: u16 = Owner::Layer(ElementType::Strand).bit();
const CARD: u16 = Owner::Layer(ElementType::Card).bit();
const CHIP: u16 = Owner::Layer(ElementType::Chip).bit();
const MODEL: u16 = Owner::Layer(ElementType::Model).bit();
const BLADES: u16 = STRAND | CARD;
const SOLIDS: u16 = CHIP | MODEL;
const LAYER: u16 = BLADES | SOLIDS;

const MUCH: &str = "How much";
const WHERE: &str = "Where";
const SHAPE: &str = "Shape";
const LATER: &str = "What can happen to it";
const FAR: &str = "Near and far";

/// The pictures a `card` can be made with; anything else is the path of the artist's own.
pub const MADE_PICTURES: &[&str] = &["round", "pointed", "lobed", "spray"];

#[allow(clippy::too_many_arguments)]
const fn row(name: &'static str, group: &'static str, kind: FieldKind, default: FieldDefault, range: [f32; 2], unit: &'static str, applies: u16, help: &'static str) -> Field {
    Field {
        name,
        group,
        kind,
        default,
        min: range[0],
        max: range[1],
        unit,
        help,
        applies,
    }
}

const fn plain(x: f32) -> FieldDefault {
    V(x, 0.0, &[])
}

pub const FIELDS: &[Field] = &[
    // the cover
    row("format", "Cover", Whole, N(1.0), [1.0, 1.0], "", COVER, "File format version, so old covers can be upgraded"),
    row("name", "Cover", Text, T(""), [0.0; 2], "", COVER, "Shown in the editor; the file name when empty"),
    row("note", "Cover", Text, T(""), [0.0; 2], "", COVER, "The designer's notes. The editor rewrites the file, so YAML comments would be lost"),
    row("seeds", "Cover", Seeds, Numbers(&[1.0, 2.0, 3.0, 4.0]), [0.0, 1e9], "", COVER, "Seeds the designer approved. A game can use only these, or any seed"),
    row("placement", "Cover", Text, T(""), [0.0; 2], "", COVER, "A `.placement` file whose maps this cover may use too, so a floor is described once"),
    row("leaves", "Cover", Text, T(""), [0.0; 2], "", COVER, "The trace it leaves where it grows, for another cover or a placement to read"),
    row("max_triangles", "Cover", Whole, N(3000.0), [1.0, 1e6], "triangles", COVER, "Budget for a square metre close by. The editor warns above it"),
    row("near", FAR, Number, N(8.0), [0.0, 1000.0], "m", COVER, "Every element is drawn out to here"),
    row("far", FAR, Number, N(40.0), [1.0, 2000.0], "m", COVER, "Nothing is drawn past here but the ground's own colour, stained to match"),
    row("steps", FAR, Whole, N(12.0), [2.0, 24.0], "", COVER, "In how many steps it thins between the two. More are smoother, and build more often"),
    row("min_pixels", FAR, Number, N(1.0), [0.0, 8.0], "pixels", COVER, "Nothing is drawn thinner than this, so it does not turn to noise at a low resolution"),
    row("ground_colour", "Ground", OptionalColour, NoColour, [0.0; 2], "", COVER, "The ground's own colour, that feet blend into with `ground_blend`"),
    // the patterns
    row("size", "Field", Number, N(4.0), [0.05, 1000.0], "m", PATTERN, "How far apart its highs and lows are"),
    row("from", "Field", Number, N(0.0), [0.0, 4.0], "×", PATTERN, "What it multiplies a number that follows it by, at its lowest"),
    row("to", "Field", Number, N(1.0), [0.0, 4.0], "×", PATTERN, "What it multiplies a number that follows it by, at its highest"),
    row("curve", "Field", Curve, Cv(&[[0.0, 0.0], [1.0, 1.0]]), [0.0, 1.0], "", PATTERN, "Reshapes it, from its lowest to its highest"),
    row(
        "turn",
        "Field",
        Number,
        N(0.0),
        [0.0, 180.0],
        "°",
        PATTERN,
        "How far the way it points swings to either side of `heading`. What bends by a field that turns bends that way; 0 leaves each to bend its own way",
    ),
    row("heading", "Field", Number, N(0.0), [0.0, 360.0], "°", PATTERN, "The way it points when it turns: 0 is +z and 90 is +x"),
    row("paint", "Field", Text, T(""), [0.0; 2], "", PATTERN, "A map laid over it, such as one painted by hand: 0.5 leaves it as it is, less lowers it and more raises it"),
    row("reseed", "Field", Whole, N(0.0), [0.0, 1e6], "", PATTERN, "Reshuffles this field alone"),
    // how much
    row("density", MUCH, Following, plain(100.0), [0.0, 4000.0], "to a m²", LAYER, "How many grow on a square metre"),
    row("gaps", MUCH, Number, N(0.0), [0.0, 1.0], "share", LAYER, "Share of the ground left in bare patches"),
    row("gap_size", MUCH, Number, N(1.5), [0.05, 100.0], "m", LAYER, "How large the bare patches are"),
    row("clump", MUCH, Number, N(0.0), [0.0, 1.0], "", LAYER, "0 is even, 1 is drawn together in tufts"),
    row("clump_size", MUCH, Number, N(0.4), [0.05, 10.0], "m", LAYER, "How far apart the tufts are"),
    row("reseed", MUCH, Whole, N(0.0), [0.0, 1e6], "", LAYER, "Reshuffles this layer alone"),
    // where
    row("needs", WHERE, Needs, NoSpans, [0.0, 1.0], "", LAYER, "Never grows where a map or a field is outside its range. A field counts from 0 to 1 here, before its `from` and `to`"),
    row("likes", WHERE, Likes, NoSpans, [0.0, 1.0], "", LAYER, "The value it prefers of each map or field, and how much it matters: the further off, the thinner it grows"),
    row("clear", WHERE, Clear, NoWeights, [0.0, 1000.0], "m", LAYER, "Distance it keeps from each named shape of the space"),
    row("edge", WHERE, Number, N(0.6), [0.0, 5.0], "m", LAYER, "How wide its edge is: it grows shorter first, then thinner"),
    // shape
    row("height", SHAPE, Varying, V(0.3, 0.2, &[]), [0.002, 20.0], "m", STRAND, "How long it is from foot to tip"),
    row("width", SHAPE, Varying, plain(0.02), [0.0005, 2.0], "m", STRAND, "How wide it is at its foot"),
    row("bend", SHAPE, Varying, V(0.3, 0.3, &[]), [0.0, 1.0], "", STRAND, "How far it bends over: 0 straight up, 1 hanging down. By a field that turns, it bends that way too"),
    row("curl", SHAPE, Varying, plain(0.0), [0.0, 1.0], "", STRAND, "How far its tip curls over by itself"),
    row("segments", SHAPE, Whole, N(2.0), [1.0, 6.0], "", STRAND, "How many pieces it bends in. The first costs 1 triangle and each more another 2"),
    row("taper", SHAPE, Number, N(1.0), [0.0, 1.0], "", STRAND, "1 narrows to a point, 0 stays as wide"),
    row("size", SHAPE, Varying, V(0.1, 0.2, &[]), [0.002, 10.0], "m", CARD, "How large it is"),
    row(
        "picture",
        SHAPE,
        ChoiceOrPath(MADE_PICTURES),
        T("round"),
        [0.0; 2],
        "",
        CARD,
        "`round`, `pointed`, `lobed` (see `lobes`), `spray` (several thin ones from one foot), or the path of a picture of your own, cut out where it is see-through",
    ),
    row("lobes", SHAPE, Whole, N(3.0), [1.0, 9.0], "", CARD, "How many a `lobed` or `spray` picture has"),
    row("upright", SHAPE, Varying, V(0.5, 0.3, &[]), [0.0, 1.0], "", CARD, "0 lies on the ground, 1 stands"),
    row("size", SHAPE, Varying, V(0.06, 0.3, &[]), [0.002, 10.0], "m", CHIP, "Its longest side"),
    row("long", SHAPE, Varying, plain(1.4), [1.0, 8.0], "×", CHIP, "Its length as a multiple of its width"),
    row("thick", SHAPE, Varying, plain(0.0), [0.0, 1.0], "share", CHIP, "Its thickness as a share of its size. 0 is a sheet, and costs the least"),
    row("sides", SHAPE, Whole, N(5.0), [3.0, 10.0], "", CHIP, "How many corners it has"),
    row("flat", SHAPE, Number, N(1.0), [0.0, 1.0], "share", CHIP, "Share of them that lie flat. The rest lie any way up"),
    row("tilt", SHAPE, Varying, V(12.0, 1.0, &[]), [0.0, 90.0], "°", CHIP | MODEL, "How far those that lie flat stray from it"),
    row("models", SHAPE, Models, NoWeights, [0.0, 100.0], "", MODEL, "Your `.glb` files, each with how often it is picked"),
    row("size", SHAPE, Varying, V(0.1, 0.2, &[]), [0.002, 10.0], "m", MODEL, "Its longest side"),
    // colour
    row("colours", "Colour", Pairs, Ps(&[["2c3a1c", "7c9440"]]), [0.0; 2], "", LAYER, "Pairs from root to tip. Each picks one, or `colour_by` runs through them"),
    row("colour_by", "Colour", Pattern, T(""), [0.0; 2], "", LAYER, "The field that says which pair, from the first at its lowest to the last at its highest"),
    row("vary", "Colour", Number, N(0.1), [0.0, 1.0], "share", LAYER, "How far each one's shade strays"),
    row("ground_blend", "Colour", Number, N(0.0), [0.0, 1.0], "share", LAYER, "Share of its height over which its foot takes the cover's `ground_colour`"),
    row("tint", "Colour", OptionalColour, NoColour, [0.0; 2], "", LAYER, "A colour it leans to"),
    row("tint_amount", "Colour", Number, N(0.0), [0.0, 1.0], "share", LAYER, "How far it leans to `tint`"),
    row("under_dark", "Colour", Number, N(0.35), [0.0, 1.0], "share", LAYER, "How much darker it gets toward the root, where others stand round it"),
    // light
    row("lit_as_ground", "Light", Number, N(1.0), [0.0, 1.0], "share", LAYER, "1 takes the light the ground takes, so it never goes black on one side; 0 is lit by its own shape"),
    row("glow_through", "Light", Number, N(0.2), [0.0, 1.0], "share", LAYER, "How much paler its thin end is painted, whatever the light"),
    row("through", "Light", Number, N(0.5), [0.0, 1.0], "share", BLADES, "How much light passes through it, so it glows with the light behind it"),
    row("through", "Light", Number, N(0.0), [0.0, 1.0], "share", SOLIDS, "How much light passes through it: none for stones, some for fallen leaves"),
    row("through_tint", "Light", OptionalColour, NoColour, [0.0; 2], "", LAYER, "Tints that light, over its own colour"),
    row("wrap", "Light", Number, N(0.4), [0.0, 1.0], "share", BLADES, "How far light wraps round it. 0 cuts off hard, as on stone"),
    row("wrap", "Light", Number, N(0.0), [0.0, 1.0], "share", SOLIDS, "How far light wraps round it. 0 cuts off hard, as on stone"),
    row("sheen", "Light", Number, N(0.0), [0.0, 1.0], "share", LAYER, "A soft highlight, for waxy or wet things"),
    row("inner_dark", "Light", Number, N(0.5), [0.0, 1.0], "share", LAYER, "How much darker its foot is in the shade. The sun's own light is left alone, unlike with `under_dark`"),
    row("variation", "Colour", Number, N(0.0), [0.0, 1.0], "share", LAYER, "How far its colour drifts across the world, so a field is not one green"),
    row("variation_size", "Colour", Number, N(6.0), [0.1, 1000.0], "m", LAYER, "How wide the patches of that drift are"),
    // ground
    row("stain", "Ground", Number, N(0.8), [0.0, 1.0], "share", LAYER, "How far it colours the ground beneath it, which is all that is left of it far off"),
    // wind
    row("wind", "Wind", Number, N(1.0), [0.0, 2.0], "×", BLADES, "Scales the scene's wind for this layer"),
    row("wind", "Wind", Number, N(0.0), [0.0, 2.0], "×", SOLIDS, "Scales the scene's wind for this layer. Stones stand still; a mushroom may nod"),
    row("stiffness", "Wind", Number, N(0.5), [0.0, 1.0], "", LAYER, "How hard it is to move: stiffer answers a gust less and slower"),
    // read by later systems
    row("presses", LATER, Number, N(1.0), [0.0, 1.0], "share", LAYER, "How flat a foot can press it. Nothing presses it yet"),
    row("rises", LATER, Number, N(6.0), [0.0, 100_000.0], "s", LAYER, "How long it takes to rise again. Nothing presses it yet"),
    row("cuts", LATER, Toggle, B(true), [0.0; 2], "", LAYER, "Whether it can be cut. Nothing cuts it yet"),
    row("burns", LATER, Number, N(0.0), [0.0, 1.0], "", LAYER, "How readily it burns. Nothing burns it yet"),
    row("regrows", LATER, Number, N(0.0), [0.0, 10_000.0], "days", LAYER, "How long it takes to grow back; 0 never does. Nothing takes it away yet"),
    row("burnt_colours", LATER, Pair, P2("0e0c0a", "2c2622"), [0.0; 2], "", LAYER, "Root to tip once burnt. Nothing burns it yet"),
    row("frozen_colours", LATER, Pair, P2("7c8c98", "dce8f0"), [0.0; 2], "", LAYER, "Root to tip once frozen. Nothing freezes it yet"),
];

/// The fields `owner` takes.
pub fn fields_of(owner: Owner) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |x| x.takes(owner))
}

/// The field `name` of `owner`.
pub fn field(name: &str, owner: Owner) -> Option<&'static Field> {
    fields_of(owner).find(|x| x.name == name)
}
