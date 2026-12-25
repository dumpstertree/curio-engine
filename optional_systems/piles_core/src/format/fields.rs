//! Every field of the `.pile` format, in the order the inspector and the docs show them.
use crate::FieldDefault::{Curve as Cv, NoColour, NoWeights, Number as N, Numbers, Pair as P2, Pairs as Ps, Text as T, Toggle as B, Value as V};
use crate::FieldKind::{Choice, ChoiceOrCurve, Curve, Models, Number, OptionalColour, Out, Pair, Pairs, Ranged, Seeds, Text, Toggle, Vector, Whole};
use crate::{Field, Owner, ShapeType};

const PILE: u16 = 1 << 15;
const STONE: u16 = 1 << ShapeType::Stone as u16;
const BLOCK: u16 = 1 << ShapeType::Block as u16;
const ROD: u16 = 1 << ShapeType::Rod as u16;
const DISC: u16 = 1 << ShapeType::Disc as u16;
const PARTS: u16 = 1 << ShapeType::Parts as u16;
const MODEL: u16 = 1 << ShapeType::Model as u16;
const PIECE: u16 = STONE | BLOCK | ROD | DISC | PARTS | MODEL;
const PART: u16 = (STONE | BLOCK | ROD | DISC) << 8;

// a shape's own field, on pieces and parts alike
const fn both(shapes: u16) -> u16 {
    shapes | shapes << 8
}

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

const WHERE: &str = "How many, where";
const LIES: &str = "How it lies";
const FALLS: &[[f32; 2]] = &[[0.0, 1.0], [1.0, 0.0]];
const SIDES: &[&str] = &["up", "north", "south", "east", "west"];
const INHERITED: &str = "Left out, the pile's own";

pub const FIELDS: &[Field] = &[
    // the pile
    field!("format", "Pile", Whole, N(1.0), 1.0, 1.0, "", PILE, "File format version, so old piles can be upgraded"),
    field!("name", "Pile", Text, T(""), 0.0, 0.0, "", PILE, "Shown in the editor; the file name when empty"),
    field!("note", "Pile", Text, T(""), 0.0, 0.0, "", PILE, "The designer's notes. The editor rewrites the file, so YAML comments would be lost"),
    field!("scale", "Pile", Ranged, V(1.0, 0.15, &[]), 0.01, 100.0, "×", PILE, "Size of the whole pile"),
    field!("seeds", "Pile", Seeds, Numbers(&[1.0, 2.0, 3.0, 4.0]), 0.0, 1e9, "", PILE, "Seeds the designer approved. A game can use only these, or any seed"),
    field!("max_triangles", "Pile", Whole, N(3000.0), 10.0, 1e6, "triangles", PILE, "Budget for the full detail pile. The editor warns above it"),
    // the heap
    field!("heap.width", "Heap", Number, N(2.0), 0.05, 50.0, "m", PILE, "How wide it is"),
    field!("heap.long", "Heap", Number, N(1.0), 1.0, 10.0, "×", PILE, "Its length as a multiple of its width"),
    field!("heap.height", "Heap", Number, N(0.6), 0.0, 20.0, "m", PILE, "How high pieces may heap on each other. 0 is one flat layer"),
    field!(
        "heap.outline",
        "Heap",
        ChoiceOrCurve(&["round", "ragged", "ring", "row"]),
        T("round"),
        0.0,
        2.0,
        "",
        PILE,
        "Its edge seen from above: `round`, `ragged`, `ring` (open in the middle), `row` (a straight bank), or a curve of the radius once round. In a ring or a row the middle is the line of its crest"
    ),
    field!("heap.profile", "Heap", Curve, Cv(FALLS), 0.0, 1.0, "share", PILE, "Its height from the middle to the edge"),
    field!("heap.core", "Heap", Toggle, B(false), 0.0, 0.0, "", PILE, "A plain mound inside, so a tall pile needs fewer pieces"),
    // how many and where
    field!("count", WHERE, Out, V(8.0, 0.0, &[]), 0.0, 500.0, "", PIECE, "How many. The curve says where more of them go, and leaves the number as it is"),
    field!("from", WHERE, Number, N(0.0), 0.0, 3.0, "share", PIECE, "Nearest the middle they lie, as a share of the pile"),
    field!("to", WHERE, Number, N(1.0), 0.0, 3.0, "share", PIECE, "Furthest from the middle they lie. Above 1 is spill round its foot"),
    field!("bunch", WHERE, Number, N(0.0), -1.0, 1.0, "", PIECE, "0 is even, 1 mostly toward the middle, -1 toward the edge"),
    field!("chance", WHERE, Number, N(1.0), 0.0, 1.0, "share", PIECE, "Chance that a pile has any of this piece"),
    field!("reseed", WHERE, Whole, N(0.0), 0.0, 1e6, "", PIECE, "Reshuffles this piece alone"),
    // where a part is
    field!("at", "Place", Vector(3), Numbers(&[0.0, 0.0, 0.0]), -4.0, 4.0, "share", PART, "Its middle, along, up and across, in shares of the whole thing's size"),
    field!("turn", "Place", Vector(3), Numbers(&[0.0, 0.0, 0.0]), -360.0, 360.0, "°", PART, "Its turn round its length, round the upright, then round the line across"),
    field!("size", "Place", Ranged, V(0.5, 0.0, &[]), 0.01, 4.0, "share", PART, "Its longest side, as a share of the whole thing's size"),
    field!("mirror", "Place", Choice(&["none", "along", "up", "across"]), T("none"), 0.0, 0.0, "", PART, "A second one on the other side of the middle"),
    field!("repeat", "Place", Whole, N(1.0), 1.0, 24.0, "", PART, "How many there are in a line"),
    field!("repeat_step", "Place", Vector(3), Numbers(&[0.1, 0.0, 0.0]), -4.0, 4.0, "share", PART, "From each one to the next, in shares of the whole thing's size"),
    field!("repeat_turn", "Place", Vector(3), Numbers(&[0.0, 0.0, 0.0]), -360.0, 360.0, "°", PART, "Turn added from each one to the next"),
    field!("repeat_size", "Place", Curve, Cv(&[]), 0.0, 2.0, "×", PART, "Their size from the first to the last"),
    // shape
    field!("size", "Shape", Out, V(0.3, 0.0, &[]), 0.005, 20.0, "m", PIECE, "Its longest side"),
    field!("tall", "Shape", Out, V(0.7, 0.0, &[]), 0.01, 4.0, "share", both(STONE), "Its height as a share of its size"),
    field!("wide", "Shape", Out, V(0.85, 0.0, &[]), 0.01, 4.0, "share", both(STONE), "Its width as a share of its size"),
    field!("tall", "Shape", Out, V(0.55, 0.0, &[]), 0.01, 4.0, "share", both(BLOCK), "Its height as a share of its size"),
    field!("wide", "Shape", Out, V(0.65, 0.0, &[]), 0.01, 4.0, "share", both(BLOCK), "Its width as a share of its size"),
    field!("tall", "Shape", Out, V(0.15, 0.0, &[]), 0.005, 4.0, "share", both(ROD), "Its thickness up and down as a share of its size, before `flat`"),
    field!("wide", "Shape", Out, V(0.15, 0.0, &[]), 0.005, 4.0, "share", both(ROD), "Its thickness across as a share of its size"),
    field!("tall", "Shape", Out, V(1.0, 0.0, &[]), 0.01, 4.0, "×", both(DISC) | PARTS | MODEL, "Its height as a multiple of its own"),
    field!("wide", "Shape", Out, V(1.0, 0.0, &[]), 0.01, 4.0, "×", both(DISC) | PARTS | MODEL, "Its width as a multiple of its own"),
    field!("rough", "Shape", Out, V(0.4, 0.0, &[]), 0.0, 1.0, "", both(STONE), "How lumpy it is"),
    field!("detail", "Shape", Whole, N(1.0), 0.0, 3.0, "", both(STONE), "How finely it is cut. Each step costs four times the triangles"),
    field!("cuts", "Shape", Whole, N(2.0), 0.0, 12.0, "", both(STONE), "Flat faces, for a split rock"),
    field!("wear", "Shape", Out, V(0.3, 0.0, &[]), 0.0, 1.0, "", both(BLOCK), "How worn its corners are"),
    field!("flat", "Shape", Out, V(1.0, 0.0, &[]), 0.02, 1.0, "", both(ROD), "1 is round, less is a flat board"),
    field!("bend", "Shape", Out, V(0.0, 0.0, &[]), -300.0, 300.0, "°", both(ROD), "How far it curves from end to end. Above 0 its ends rise"),
    field!("ends", "Shape", Out, V(0.0, 0.0, &[]), 0.0, 3.0, "", both(ROD), "How far its ends swell"),
    field!("broken", "Shape", Out, V(0.0, 0.0, &[]), 0.0, 1.0, "share", both(BLOCK | ROD), "Chance that an end is snapped off"),
    field!("thick", "Shape", Out, V(0.12, 0.0, &[]), 0.005, 2.0, "share", both(DISC), "Its thickness as a share of its size"),
    field!("dish", "Shape", Out, V(0.0, 0.0, &[]), 0.0, 1.0, "share", both(DISC), "How far its rim stands over its middle, as a share of its size"),
    field!("models", "Shape", Models, NoWeights, 0.0, 100.0, "", MODEL, "Your `.glb` files, each with how often it is picked"),
    field!("flat_shaded", "Shape", Toggle, B(true), 0.0, 0.0, "", PIECE | PART, "Hard facets for a low poly look"),
    // how it lies
    field!(
        "rest",
        LIES,
        Choice(&["tumbled", "flat", "upright", "leaning", "stacked"]),
        T("tumbled"),
        0.0,
        0.0,
        "",
        PIECE,
        "`tumbled` (any way up), `flat` (on its broadest side), `upright`, `leaning` (against the pile or a wall) or `stacked` (square on what is below)"
    ),
    field!("tilt", LIES, Out, V(10.0, 1.0, &[]), 0.0, 90.0, "°", PIECE, "How far it strays from that"),
    field!(
        "face",
        LIES,
        Choice(&["any", "out", "around", "along"]),
        T("any"),
        0.0,
        0.0,
        "",
        PIECE,
        "Which way its long side points: `any`, `out` from the middle, `around` it, or `along` the pile"
    ),
    field!("sink", LIES, Out, V(0.1, 0.0, &[]), 0.0, 1.0, "share", PIECE, "Share of it buried in what is below"),
    field!("overlap", LIES, Number, N(0.15), 0.0, 1.0, "share", PIECE, "How far it may press further into others to lie steady"),
    // colours
    field!("colours", "Colours", Pairs, Ps(&[["5c5a58", "9a9690"]]), 0.0, 0.0, "", PILE, "Pairs from foot to top. Each piece picks one"),
    field!("vary", "Colours", Number, N(0.1), 0.0, 1.0, "share", PILE, "How far each piece's shade strays"),
    field!("edges", "Colours", Number, N(0.2), 0.0, 1.0, "share", PILE, "How much paler worn edges are"),
    field!("under_dark", "Colours", Number, N(0.4), 0.0, 1.0, "share", PILE, "How dark it gets deep between pieces"),
    field!("cover", "Colours", Number, N(0.0), 0.0, 1.0, "share", PILE, "How much of it a coating covers: moss, snow, dust"),
    field!("cover_colours", "Colours", Pair, P2("3c5a28", "6a8a3c"), 0.0, 0.0, "", PILE, "The coating's colours"),
    field!("cover_side", "Colours", Choice(SIDES), T("up"), 0.0, 0.0, "", PILE, "The side the coating is on; north is -z"),
    field!("ground_colour", "Colours", OptionalColour, NoColour, 0.0, 0.0, "", PILE, "Colour its foot fades into"),
    field!("ground_blend", "Colours", Number, N(0.2), 0.0, 10.0, "m", PILE, "Over what height its foot fades"),
    field!("tint", "Colours", OptionalColour, NoColour, 0.0, 0.0, "", PILE, "A colour the game leans it to"),
    field!("tint_amount", "Colours", Number, N(0.0), 0.0, 1.0, "share", PILE, "How far it leans to `tint`"),
    field!("colours", "Colours", Pairs, Ps(&[["5c5a58", "9a9690"]]), 0.0, 0.0, "", PIECE | PART, INHERITED),
    field!("vary", "Colours", Number, N(0.1), 0.0, 1.0, "share", PIECE, INHERITED),
    field!("edges", "Colours", Number, N(0.2), 0.0, 1.0, "share", PIECE | PART, INHERITED),
    field!("cover", "Colours", Number, N(0.0), 0.0, 1.0, "share", PIECE | PART, INHERITED),
    field!("cover_colours", "Colours", Pair, P2("3c5a28", "6a8a3c"), 0.0, 0.0, "", PIECE | PART, INHERITED),
    field!("cover_side", "Colours", Choice(SIDES), T("up"), 0.0, 0.0, "", PIECE | PART, INHERITED),
];

/// The fields `owner` takes.
pub fn fields_of(owner: Owner) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |x| x.takes(owner))
}

/// The field `name` of `owner`.
pub fn field(name: &str, owner: Owner) -> Option<&'static Field> {
    fields_of(owner).find(|x| x.name == name)
}
