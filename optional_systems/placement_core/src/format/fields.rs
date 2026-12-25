//! Every field of the `.placement` format, in the order the inspector and the docs show them.
use crate::FieldDefault::{None as Unset, Number as N, Span as S, Text as T};
use crate::FieldKind::{Amounts, Around, At, Choice, Colour, Curve, Data, Ends, Likes, Model, Name, Names, Needs, Number, Span, Text, Toggle, Turn, Whole, WholeSpan};
use crate::{Field, FieldDefault, FieldKind, MapType, NameKind, Owner};

const NEAR: u16 = Owner::Map(MapType::Near).bit();
const NOISE: u16 = Owner::Map(MapType::Noise).bit();
const TAG: u16 = Owner::Map(MapType::Tag).bit();
const HEIGHT: u16 = Owner::Map(MapType::Height).bit();
const SLOPE: u16 = Owner::Map(MapType::Slope).bit();
const TRACE: u16 = Owner::Map(MapType::Trace).bit();
const MIX: u16 = Owner::Map(MapType::Mix).bit();
const MAPS: u16 = 0xff;
const RULE: u16 = Owner::Rule.bit();
const AREA: u16 = Owner::Area.bit();
const GATHERED: u16 = Owner::Gathered.bit();
const LOOK: u16 = Owner::Look.bit();
const FAR: f32 = 10_000.0;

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
    // maps
    row("shape", "What", Name(NameKind::Shape), Unset, [0.0; 2], "", NEAR, "The named shape it is near to"),
    row("range", "What", Number, N(5.0), [0.01, FAR], "units", NEAR, "How far from the shape it fades to 0"),
    row("blocked_by", "What", Names(NameKind::Shape), Unset, [0.0; 2], "", NEAR, "Shapes that stop it"),
    row("path", "What", Choice(&["straight", "around"]), T("straight"), [0.0; 2], "", NEAR, "`straight` stops at what blocks it; `around` goes round it, and fades by the way it went"),
    row("add", "What", Toggle, Unset, [0.0; 2], "", NEAR, "Many sources add up; otherwise the nearest counts"),
    row("size", "What", Number, N(6.0), [0.01, FAR], "units", NOISE, "How large the patches are"),
    row("values", "What", Amounts(NameKind::Tag), Unset, [0.0, 1.0], "", TAG, "The value for each tag; the highest where a square has several"),
    row("other", "What", Number, N(0.0), [0.0, 1.0], "", TAG, "The value where a square has none of the tags"),
    row("from", "What", Number, N(0.0), [-FAR, FAR], "units", HEIGHT, "The height that gives 0"),
    row("to", "What", Number, N(1.0), [-FAR, FAR], "units", HEIGHT, "The height that gives 1"),
    row("steepest", "What", Number, N(45.0), [1.0, 90.0], "°", SLOPE, "The slope that gives 1"),
    row("trace", "What", Name(NameKind::Trace), Unset, [0.0; 2], "", TRACE, "The trace to read, as named by a rule's `leaves`"),
    row("maps", "What", Names(NameKind::Map), Unset, [0.0; 2], "", MIX, "The maps to combine"),
    row("how", "What", Choice(&["lowest", "highest", "sum", "product"]), T("lowest"), [0.0; 2], "", MIX, "How they are combined"),
    row("curve", "Reshape", Curve, Unset, [0.0, 1.0], "", MAPS, "Reshapes the value; none leaves it as it is"),
    row("out", "Reshape", Ends, S(0.0, 1.0), [0.0, 1.0], "", MAPS, "What 0 and 1 become; [1, 0] turns the map upside down"),
    row("stir", "Reshape", Number, N(0.0), [0.0, 1.0], "", MAPS, "Noise mixed in, so edges look natural"),
    // rules, areas and gathered pieces
    row(
        "things",
        "What",
        Amounts(NameKind::Thing),
        Unset,
        [0.0, 1000.0],
        "",
        RULE | GATHERED,
        "Names of what it places, each with its weight. Any text: they mean something only to the game",
    ),
    row("from", "What", Name(NameKind::Rule), Unset, [0.0; 2], "", RULE, "Another rule to start from; only what differs is written"),
    row("note", "What", Text, Unset, [0.0; 2], "", MAPS | RULE | AREA | GATHERED, "The designer's notes. The editor rewrites the file, so YAML comments would be lost"),
    row("at", "Where", At, Unset, [0.0; 2], "", RULE, "`anywhere`, or `along` the lines of a named shape. A clearance from that same shape sets how far beside the line things stand"),
    row("needs", "Where", Needs, Unset, [0.0, 1.0], "", RULE | AREA | GATHERED, "Never placed where a map is outside its range"),
    row("likes", "Where", Likes, Unset, [0.0, 1.0], "", RULE, "The value it prefers of each map, and how much it cares: the further off, the lower the spot's score"),
    row("tags", "Where", Names(NameKind::Tag), Unset, [0.0; 2], "", RULE | AREA, "Tags a square must have, all of them"),
    row("not_tags", "Where", Names(NameKind::Tag), Unset, [0.0; 2], "", RULE | AREA, "Tags a square must not have"),
    row("areas", "Where", Names(NameKind::Area), Unset, [0.0; 2], "", RULE, "Areas it stays in: a square must be in at least one"),
    row("not_areas", "Where", Names(NameKind::Area), Unset, [0.0; 2], "", RULE, "Areas it keeps out of"),
    row("chance", "How many", Number, N(0.3), [0.0, 1.0], "", RULE, "Chance that a good square is tried, multiplied by the square's score"),
    row("max", "How many", Whole, N(50.0), [0.0, 100_000.0], "", RULE, "The most placed, not counting what is gathered round them"),
    row("max_per", "How many", Choice(&["space", "hundred"]), T("space"), [0.0; 2], "", RULE, "`max` counts for the whole `space`, or for each `hundred` open square units"),
    row("group", "How many", WholeSpan, S(1.0, 1.0), [1.0, 100.0], "", RULE, "How many go down together"),
    row("count", "How many", WholeSpan, S(2.0, 5.0), [0.0, 200.0], "", GATHERED, "How many are gathered round each one"),
    row("reseed", "How many", Whole, N(0.0), [0.0, 1_000_000.0], "", RULE, "Reshuffles this rule alone"),
    row("spacing", "Room", Number, N(1.5), [0.0, FAR], "units", RULE, "Distance from anything placed: the average of the two things' spacings"),
    row("spacing", "Room", Number, N(0.5), [0.0, FAR], "units", GATHERED, "Distance from anything placed but what it is gathered round: the average of the two things' spacings"),
    row("radius", "Room", Span, S(0.5, 2.0), [0.0, FAR], "units", GATHERED, "Distance from what it is gathered round"),
    row("apart", "Room", Number, N(0.0), [0.0, FAR], "units", RULE, "Distance from others of the same rule, other than its own group"),
    row("clear", "Room", Amounts(NameKind::Shape), Unset, [0.0, FAR], "units", RULE | GATHERED, "Distance from each named shape"),
    row(
        "leaves",
        "Room",
        Amounts(NameKind::Trace),
        Unset,
        [0.0, FAR],
        "units",
        RULE,
        "Traces it leaves and how far each spreads, for later rules to read through a `trace` map: 1 over the inner half, fading to 0 at the edge",
    ),
    row("scale", "Size", Span, S(1.0, 1.0), [0.001, 1000.0], "×", RULE | GATHERED, "Size it stands at"),
    row("scale_by_fit", "Size", Number, N(0.0), [0.0, 1.0], "", RULE, "How far scale follows how well the spot suits it, and not chance"),
    row("lift", "Size", Span, S(0.0, 0.0), [-FAR, FAR], "units", RULE, "Height above the space"),
    row("turn", "Facing", Turn, Unset, [0.0; 2], "", RULE, "`any`, `toward` or `away` from a named shape, or `down_slope`"),
    row("turn_vary", "Facing", Number, N(0.0), [0.0, 180.0], "°", RULE, "How far it strays from that, either way"),
    row("around", "Around", Around, Unset, [0.0; 2], "", RULE, "Smaller things gathered round each one: pieces the file names under `gathered`, or the rule's own"),
    row("data", "Data", Data, Unset, [0.0; 2], "", RULE, "Any names and values, handed to the game untouched"),
    // preview only
    row("colour", "Preview", Colour, Unset, [0.0; 2], "", LOOK, "Colour in the editor's preview; picked from the name when left out"),
    row("size", "Preview", Number, N(1.0), [0.01, 1000.0], "units", LOOK, "How wide it is at scale 1 in the preview"),
    row("model", "Preview", Model, Unset, [0.0; 2], "", LOOK, "A `.glb` to show in the 3D preview"),
];

/// The field called `name` that `owner` takes.
pub fn field(name: &str, owner: Owner) -> Option<&'static Field> {
    FIELDS.iter().find(|x| x.name == name && x.takes(owner))
}
