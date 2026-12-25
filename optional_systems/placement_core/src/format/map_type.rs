/// How a map gets its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapType {
    Near,
    Noise,
    Tag,
    Height,
    Slope,
    Trace,
    Mix,
    Game,
}

impl MapType {
    pub const ALL: [MapType; 8] = [MapType::Near, MapType::Noise, MapType::Tag, MapType::Height, MapType::Slope, MapType::Trace, MapType::Mix, MapType::Game];

    pub fn name(self) -> &'static str {
        match self {
            MapType::Near => "near",
            MapType::Noise => "noise",
            MapType::Tag => "tag",
            MapType::Height => "height",
            MapType::Slope => "slope",
            MapType::Trace => "trace",
            MapType::Mix => "mix",
            MapType::Game => "game",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            MapType::Near => "1 at a named shape, fading with distance",
            MapType::Noise => "Smooth random patches",
            MapType::Tag => "A set value for each tag",
            MapType::Height => "How high the space is",
            MapType::Slope => "How steep the space is",
            MapType::Trace => "What earlier rules left behind",
            MapType::Mix => "Other maps combined",
            MapType::Game => "A map the game supplies, by this map's id",
        }
    }

    pub fn parse(text: &str) -> Option<MapType> {
        MapType::ALL.into_iter().find(|x| x.name() == text)
    }
}
