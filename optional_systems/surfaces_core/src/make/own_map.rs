/// What a floor or a wall knows of itself, by its place in `OWN_MAPS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnMap {
    Up,
    Foot,
    Top,
    Corner,
    FacesUp,
    Shade,
}

impl OwnMap {
    pub fn parse(name: &str) -> Option<OwnMap> {
        const ALL: [OwnMap; 6] = [OwnMap::Up, OwnMap::Foot, OwnMap::Top, OwnMap::Corner, OwnMap::FacesUp, OwnMap::Shade];
        crate::OWN_MAPS
            .iter()
            .position(|x| *x == name)
            .map(|i| ALL[i])
    }
}
