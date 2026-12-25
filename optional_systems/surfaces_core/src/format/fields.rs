//! Every field of the `.surface` format, in the order the inspector and the docs show them.
use crate::FieldDefault::{Colour as C1, Colours as Cs, Curve as Cv, NoSpans, NoWeights, Number as N, Numbers, Text as T, Toggle as B};
use crate::FieldKind::{Choice, Clear, Colour, Colours, Curve, Likes, Map, Needs, Number, Picture, Seeds, Spot, Text, Toggle, Two, Whole};
use crate::{Field, FieldDefault, FieldKind, LayerType, Owner};

const SURFACE: u16 = Owner::Surface.bit();
const BASE: u16 = Owner::Base.bit();
const PATTERN: u16 = Owner::Pattern.bit();
const MISSING: u16 = Owner::Layer(LayerType::Missing).bit();
const CRACK: u16 = Owner::Layer(LayerType::Crack).bit();
const CHIP: u16 = Owner::Layer(LayerType::Chip).bit();
const STAIN: u16 = Owner::Layer(LayerType::Stain).bit();
const RUN: u16 = Owner::Layer(LayerType::Run).bit();
const GROWTH: u16 = Owner::Layer(LayerType::Growth).bit();
const DUST: u16 = Owner::Layer(LayerType::Dust).bit();
const WORN: u16 = Owner::Layer(LayerType::Worn).bit();
const MARK: u16 = Owner::Layer(LayerType::Mark).bit();
const BLOB: u16 = STAIN | GROWTH | DUST | WORN;
const LAYER: u16 = MISSING | CRACK | CHIP | BLOB | RUN | MARK;

const MUCH: &str = "How much";
const WHERE: &str = "Where";
const COLOUR: &str = "Colour";
const EDGE: &str = "Edge";

/// How the pieces can lie.
pub const PATTERNS: &[&str] = &["none", "slabs", "tiles", "bricks", "cobbles", "planks", "plates"];
/// How a layer can treat the pieces.
pub const FOLLOWS: &[&str] = &["none", "piece", "joints", "edges"];
/// What a floor and a wall know of themselves, for `needs` and `likes` to name beside the ground's maps.
pub const OWN_MAPS: &[&str] = &["up", "foot", "top", "corner", "faces_up", "shade"];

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

pub const FIELDS: &[Field] = &[
    // the surface
    row("format", "Surface", Whole, N(1.0), [1.0, 1.0], "", SURFACE, "File format version, so old surfaces can be upgraded"),
    row("name", "Surface", Text, T(""), [0.0; 2], "", SURFACE, "Shown in the editor; the file name when empty"),
    row("note", "Surface", Text, T(""), [0.0; 2], "", SURFACE, "The designer's notes. The editor rewrites the file, so YAML comments would be lost"),
    row("seeds", "Surface", Seeds, Numbers(&[1.0, 2.0, 3.0, 4.0]), [0.0, 1e9], "", SURFACE, "Seeds the designer approved. A game can use only these, or any seed"),
    row("age", "Surface", Number, N(0.5), [0.0, 1.0], "", SURFACE, "0 is newly laid and 1 a ruin. It moves every layer along its `with_age`"),
    row("age_by", "Surface", Map, T(""), [0.0; 2], "", SURFACE, "A map that says how old each place is, in place of `age`"),
    row("near", "Surface", Number, N(1.0), [0.05, 50.0], "m", SURFACE, "How far from a wall's foot, top or corner `foot`, `top` and `corner` fade to 0"),
    row("placement", "Surface", Text, T(""), [0.0; 2], "", SURFACE, "A `.placement` file whose maps this surface may use too, so a floor is described once"),
    // the base
    row("colours", "Base", Colours, Cs(&["585044", "70665a"]), [0.0; 2], "", BASE, "What is under the pieces, dark to light, in broad patches. Laid over a mesh, the mesh's own colour"),
    row("size", "Base", Number, N(2.3), [0.05, 100.0], "m", BASE, "How large its patches are"),
    row("grit", "Base", Number, N(0.2), [0.0, 1.0], "share", BASE, "How much of it is strewn with small lumps, light on top and dark below"),
    // the pattern
    row(
        "kind",
        "Pattern",
        Choice(PATTERNS),
        T("none"),
        [0.0; 2],
        "",
        PATTERN,
        "`slabs` are rough rows of many widths, `tiles` a square grid, `bricks` rows each half a brick on, `cobbles` rounded, `planks` long boards, `plates` panels, and `none` leaves the base",
    ),
    row("size", "Pattern", Two, Numbers(&[1.2, 0.8]), [0.05, 50.0], "m", PATTERN, "How long a piece is along its row, and across it. A cobble takes only the first"),
    row("gap", "Pattern", Number, N(0.06), [0.0, 2.0], "m", PATTERN, "How wide the joints are"),
    row("turn", "Pattern", Number, N(0.0), [-180.0, 180.0], "°", PATTERN, "How far the whole pattern is turned"),
    row("uneven", "Pattern", Number, N(0.5), [0.0, 1.0], "", PATTERN, "How much the pieces differ in size and stray from their place"),
    row("rivets", "Pattern", Number, N(0.0), [0.0, 5.0], "m", PATTERN, "How far apart the rivets round each piece are; 0 for none"),
    row("reseed", "Pattern", Whole, N(0.0), [0.0, 1e6], "", PATTERN, "Reshuffles the pieces alone"),
    row("colours", COLOUR, Colours, Cs(&["8c8880"]), [0.0; 2], "", PATTERN, "Each piece picks one"),
    row("chequer", COLOUR, Toggle, B(false), [0.0; 2], "", PATTERN, "Pieces take the first two colours turn about, where they lie in a grid"),
    row("vary", COLOUR, Number, N(0.12), [0.0, 1.0], "share", PATTERN, "How much lighter or darker one piece is than the next"),
    row("joint", COLOUR, Colour, C1("4a4438"), [0.0; 2], "", PATTERN, "What lies between the pieces"),
    row("veins", COLOUR, Number, N(0.0), [0.0, 1.0], "share", PATTERN, "How plain the veins in the pieces are"),
    row("vein", COLOUR, Colour, C1("ffffff"), [0.0; 2], "", PATTERN, "The veins' colour"),
    row("grain", COLOUR, Number, N(0.0), [0.0, 1.0], "share", PATTERN, "How plain the lines along each piece are, as in sawn wood"),
    row("edge", EDGE, Number, N(0.2), [0.0, 1.0], "share", PATTERN, "How much lighter the edge the light catches is, and darker the other"),
    row("border", EDGE, Number, N(0.0), [0.0, 10.0], "m", PATTERN, "How wide a plain band along the walls is; 0 for none. Floors only"),
    row("border_colour", EDGE, Colour, C1("8c8880"), [0.0; 2], "", PATTERN, "The band's colour"),
    // how much
    row("amount", MUCH, Number, N(0.3), [0.0, 1.0], "share", LAYER & !MARK, "How much of it there is at its oldest: about the share of the surface, or of the pieces, it takes"),
    row("amount", MUCH, Number, N(1.0), [0.0, 1.0], "share", MARK, "How much of the paint is left"),
    row("size", MUCH, Number, N(5.0), [0.05, 100.0], "m", MISSING, "How large the patches of missing pieces are"),
    row("size", MUCH, Number, N(1.5), [0.05, 50.0], "m", CRACK, "How long a crack is. One that follows `piece` crosses its piece instead"),
    row("size", MUCH, Number, N(0.12), [0.01, 5.0], "m", CHIP, "How far in from its edge a piece is broken"),
    row("size", MUCH, Number, N(1.5), [0.05, 50.0], "m", BLOB, "How large its patches are"),
    row("size", MUCH, Number, N(0.17), [0.01, 5.0], "m", RUN, "How wide a streak is"),
    row("size", MUCH, Number, N(1.0), [0.02, 50.0], "m", MARK, "How wide the picture is"),
    row("length", MUCH, Number, N(2.0), [0.05, 50.0], "m", RUN, "How long the longest streak is"),
    row("single", MUCH, Number, N(0.0), [0.0, 1.0], "share", MISSING, "The chance of any other piece being gone by itself"),
    row("forks", MUCH, Number, N(0.4), [0.0, 1.0], "share", CRACK, "How many of the cracks fork"),
    row(
        "with_age",
        MUCH,
        Curve,
        Cv(&[[0.0, 0.0], [1.0, 1.0]]),
        [0.0, 1.0],
        "",
        LAYER & !MARK,
        "How much of `amount` there is by each age. Wear never heals, so where it falls it stays at its highest",
    ),
    row("with_age", MUCH, Curve, Cv(&[]), [0.0, 1.0], "", MARK, "How much of `amount` there is by each age. A mark may fade"),
    row("reseed", MUCH, Whole, N(0.0), [0.0, 1e6], "", LAYER, "Reshuffles this layer alone"),
    // where
    row(
        "follows",
        WHERE,
        Choice(FOLLOWS),
        T("none"),
        [0.0; 2],
        "",
        STAIN | RUN | GROWTH | WORN,
        "`piece` keeps it inside one, `joints` to the gaps and what is next to them, `edges` to the pieces' edges, and `none` runs over them all",
    ),
    row(
        "follows",
        WHERE,
        Choice(FOLLOWS),
        T("piece"),
        [0.0; 2],
        "",
        CRACK,
        "`piece` keeps each crack inside one, `joints` to the gaps, `edges` to the pieces' edges, and `none` runs over them all",
    ),
    row(
        "follows",
        WHERE,
        Choice(FOLLOWS),
        T("joints"),
        [0.0; 2],
        "",
        DUST,
        "`joints` gathers in the gaps as well as in corners, `edges` along the pieces' edges, `piece` inside one, and `none` in corners first and then all over",
    ),
    row("spread", WHERE, Number, N(0.25), [0.01, 10.0], "m", BLOB | CRACK, "How far from the joints or edges it follows it can reach"),
    row("needs", WHERE, Needs, NoSpans, [0.0, 1.0], "", LAYER, "Never where a map is outside its range. A map of the ground, or `up`, `foot`, `top`, `corner`, `faces_up` or `shade`"),
    row("likes", WHERE, Likes, NoSpans, [0.0, 1.0], "", LAYER, "The value it prefers of each map, and how much it matters: the further off, the less there is"),
    row("clear", WHERE, Clear, NoWeights, [0.0, 1000.0], "m", LAYER, "Distance it keeps from each named shape of the space"),
    row("at", WHERE, Spot, T(""), [0.0; 2], "", MARK, "The shape, the spot on a wall or the placement's rule it is painted at. Empty paints one in the middle of the floor and of each wall"),
    row("at", WHERE, Spot, T(""), [0.0; 2], "", RUN, "The shape or the spot on a wall it starts from, instead of an edge"),
    row("offset", WHERE, Two, Numbers(&[0.0, 0.0]), [-50.0, 50.0], "m", MARK, "How far from there it is painted: across, and down or along"),
    row("turn", WHERE, Number, N(0.0), [-180.0, 180.0], "°", MARK, "How far it is turned"),
    row("rises", WHERE, Toggle, B(false), [0.0; 2], "", RUN, "Goes up and widens, as what a flame leaves over it does"),
    row("leaves", WHERE, Text, T(""), [0.0; 2], "", LAYER, "The name of a map of it, for a cover or a placement to read"),
    // colour
    row("picture", COLOUR, Picture, T(""), [0.0; 2], "", MARK, "The path of your picture. It is not painted where that is see-through"),
    row("colours", COLOUR, Colours, Cs(&["1e1a18"]), [0.0; 2], "", CRACK, "Its colour"),
    row("colours", COLOUR, Colours, Cs(&["3a352e"]), [0.0; 2], "", CHIP | STAIN | RUN, "Its colours, one or a few by patches"),
    row("colours", COLOUR, Colours, Cs(&["3c5a28", "88a848"]), [0.0; 2], "", GROWTH, "Its colours, dark to light, in clumps"),
    row("colours", COLOUR, Colours, Cs(&["6a6252", "8a806c"]), [0.0; 2], "", DUST, "Its colours, dark to light"),
    row("colours", COLOUR, Colours, Cs(&["c8c2b4"]), [0.0; 2], "", WORN, "What it is worn toward"),
    row("strength", COLOUR, Number, N(0.6), [0.0, 1.0], "share", CRACK | CHIP | STAIN | RUN, "How far it hides what is under it"),
    row("strength", COLOUR, Number, N(0.9), [0.0, 1.0], "share", GROWTH | DUST | MARK, "How far it hides what is under it"),
    row("strength", COLOUR, Number, N(0.4), [0.0, 1.0], "share", WORN, "How far it hides what is under it"),
    // edge
    row("width", EDGE, Number, N(0.02), [0.001, 1.0], "m", CRACK, "How wide it is. It is never thinner than a texel"),
    row("spill", EDGE, Number, N(0.4), [0.0, 1.0], "", MISSING, "How far the base has drifted over the pieces beside a patch"),
    row("soft", EDGE, Number, N(0.5), [0.0, 1.0], "", STAIN | DUST | WORN, "How slowly it fades out at its edge"),
    row("soft", EDGE, Number, N(0.0), [0.0, 1.0], "", GROWTH, "How slowly it fades out at its edge"),
    row("ragged", EDGE, Number, N(0.2), [0.0, 1.0], "", STAIN | RUN | WORN | DUST, "How broken up its edge is"),
    row("ragged", EDGE, Number, N(0.6), [0.0, 1.0], "", GROWTH | CHIP, "How broken up its edge is"),
];

/// The fields `owner` takes.
pub fn fields_of(owner: Owner) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |x| x.takes(owner))
}

/// The field `name` of `owner`.
pub fn field(name: &str, owner: Owner) -> Option<&'static Field> {
    fields_of(owner).find(|x| x.name == name)
}
