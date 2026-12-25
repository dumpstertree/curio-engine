use crate::format::{read, write};
use crate::{Around, Field, Filler, Fix, ListKind, MapType, NameKind, Owner, Piece, PlaceOptions, Placed, Setting, Space, StandIn, field};
use std::collections::BTreeMap;

/// What a `.placement` file says: the maps, the rules in the order they run, the pieces they share, and the preview's own
/// settings, which never change the result.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlacementFile {
    pub note: String,
    pub maps: Vec<Piece>,
    pub areas: Vec<Piece>,
    pub gathered: Vec<Piece>,
    pub rules: Vec<Piece>,
    /// Preview only: how things are drawn, by the thing's name.
    pub looks: Vec<Piece>,
    /// Preview only: the sample or `.space` file last looked at.
    pub space: String,
    /// Preview only: what stands in for maps the game supplies.
    pub stand_ins: BTreeMap<String, StandIn>,
}

impl PlacementFile {
    /// Never fails: what cannot be read is left out or put right, and listed.
    pub fn read(text: &str) -> (PlacementFile, Vec<Fix>) {
        read::read(text)
    }

    pub fn write(&self) -> String {
        write::write(self)
    }

    pub fn list(&self, kind: ListKind) -> &Vec<Piece> {
        match kind {
            ListKind::Rules => &self.rules,
            ListKind::Maps => &self.maps,
            ListKind::Areas => &self.areas,
            ListKind::Gathered => &self.gathered,
            ListKind::Looks => &self.looks,
        }
    }

    pub fn list_mut(&mut self, kind: ListKind) -> &mut Vec<Piece> {
        match kind {
            ListKind::Rules => &mut self.rules,
            ListKind::Maps => &mut self.maps,
            ListKind::Areas => &mut self.areas,
            ListKind::Gathered => &mut self.gathered,
            ListKind::Looks => &mut self.looks,
        }
    }

    pub fn find(&self, kind: ListKind, id: &str) -> Option<&Piece> {
        self.list(kind).iter().find(|x| x.id == id)
    }

    /// `base`, or `base_2` and so on when the list has it already.
    pub fn new_id(&self, kind: ListKind, base: &str) -> String {
        let base = if base.trim().is_empty() { "new" } else { base.trim() };
        let taken = |id: &str| self.find(kind, id).is_some();
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|n| format!("{base}_{n}"))
            .find(|id| !taken(id))
            .unwrap_or_default()
    }

    // the rule and those it starts from, itself first
    fn ancestry<'a>(&'a self, rule: &'a Piece) -> Vec<&'a Piece> {
        let mut chain = vec![rule];
        while let Some(next) = self.find(ListKind::Rules, chain[chain.len() - 1].get("from").text()) {
            if chain.iter().any(|x| x.id == next.id) {
                break;
            }
            chain.push(next);
        }
        chain
    }

    /// What `rule` gets from the rules it starts from, for the fields it does not set itself.
    pub fn inherited(&self, rule: &Piece) -> BTreeMap<String, Setting> {
        let mut out = BTreeMap::new();
        for parent in self.ancestry(rule).into_iter().skip(1) {
            for (name, setting) in &parent.settings {
                if name != "from" && name != "note" && !rule.settings.contains_key(name) && !out.contains_key(name) {
                    out.insert(name.clone(), setting.clone());
                }
            }
        }
        out
    }

    /// `rule` with everything it starts from filled in.
    pub fn resolved(&self, rule: &Piece) -> Piece {
        let mut out = rule.clone();
        out.settings.extend(self.inherited(rule));
        out
    }

    fn each_setting(&self, mut found: impl FnMut(ListKind, &Piece, &'static Field, &Setting)) {
        for kind in ListKind::ALL {
            for piece in self.list(kind) {
                for (name, setting) in &piece.settings {
                    if let Some(field) = field(name, piece.owner) {
                        found(kind, piece, field, setting);
                    }
                }
            }
        }
    }

    /// What uses the name, in words such as `rule ferns`.
    pub fn uses(&self, of: NameKind, name: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        self.each_setting(|kind, piece, field, setting| {
            let mut used = false;
            setting
                .clone()
                .each_name(field.kind, &mut |x, n| used |= x == of && n == name);
            let user = format!("{} {}", kind.names().word(), piece.title());
            if used && !out.contains(&user) {
                out.push(user);
            }
        });
        out
    }

    /// The ids of the rules that use the name, also through the maps, areas, pieces and rules between them.
    pub fn rules_using(&self, of: NameKind, name: &str) -> Vec<String> {
        let mut seen: Vec<(NameKind, String)> = vec![(of, name.to_string())];
        let mut i = 0;
        while i < seen.len() {
            let (of, name) = seen[i].clone();
            self.each_setting(|kind, piece, field, setting| {
                let mut used = false;
                setting
                    .clone()
                    .each_name(field.kind, &mut |x, n| used |= x == of && *n == name);
                let user = (kind.names(), piece.id.clone());
                if used && kind != ListKind::Looks && !seen.contains(&user) {
                    seen.push(user);
                }
            });
            i += 1;
        }
        seen.into_iter()
            .filter(|x| x.0 == NameKind::Rule)
            .map(|x| x.1)
            .collect()
    }

    /// Every name of a kind the file has: what it defines, and what its fields mention.
    pub fn names(&self, of: NameKind) -> Vec<String> {
        let mut out: Vec<String> = ListKind::ALL
            .into_iter()
            .filter(|x| x.names() == of && *x != ListKind::Looks)
            .flat_map(|x| self.list(x).iter().map(|p| p.id.clone()))
            .collect();
        if matches!(of, NameKind::Thing | NameKind::Trace | NameKind::Shape | NameKind::Tag) {
            self.each_setting(|_, _, field, setting| {
                setting.clone().each_name(field.kind, &mut |x, n| {
                    if x == of && !out.contains(n) {
                        out.push(n.clone());
                    }
                });
            });
        }
        out
    }

    /// Renames a map, area, gathered piece, thing or trace everywhere it is used. False when the name is taken or empty.
    /// A rule's id is not renamed, as its random choices come from it: change its `name`.
    pub fn rename(&mut self, of: NameKind, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || new == old || of == NameKind::Rule || self.names(of).iter().any(|x| x == new) {
            return false;
        }
        for kind in ListKind::ALL {
            for piece in self.list_mut(kind) {
                if kind.names() == of && piece.id == old {
                    piece.id = new.to_string();
                }
                for (name, setting) in &mut piece.settings {
                    if let Some(field) = field(name, piece.owner) {
                        setting.each_name(field.kind, &mut |x, n| {
                            if x == of && n == old {
                                *n = new.to_string();
                            }
                        });
                    }
                }
            }
        }
        if of == NameKind::Map {
            if let Some(x) = self.stand_ins.remove(old) {
                self.stand_ins.insert(new.to_string(), x);
            }
        }
        true
    }

    /// Names the file uses that neither it nor `space` supplies, and loops. Each counts as empty: a map as 0 everywhere,
    /// a shape as nowhere, a tag as on no square.
    pub fn check(&self, space: &Space) -> Vec<Fix> {
        let mut fixes = vec![];
        let traces: Vec<String> = self
            .rules
            .iter()
            .flat_map(|x| x.get("leaves").amounts())
            .map(|x| x.0)
            .collect();
        self.each_setting(|kind, piece, field, setting| {
            let at = format!("{}/{}/{}", kind.key(), piece.id, field.name);
            setting.clone().each_name(field.kind, &mut |of, name| {
                let there = match of {
                    NameKind::Rule => self.find(ListKind::Rules, name).is_some(),
                    NameKind::Map => self.find(ListKind::Maps, name).is_some(),
                    NameKind::Area => self.find(ListKind::Areas, name).is_some(),
                    NameKind::Gathered => self.find(ListKind::Gathered, name).is_some(),
                    NameKind::Shape => space.shape(name).is_some(),
                    NameKind::Tag => space.tags.contains_key(name),
                    NameKind::Trace => traces.contains(name),
                    NameKind::Thing => true,
                };
                if !there {
                    let whose = if matches!(of, NameKind::Shape | NameKind::Tag) { "the space" } else { "the file" };
                    fixes.push(Fix::new(&at, format!("{whose} has no {} `{name}`", of.word())));
                }
            });
        });
        for map in self
            .maps
            .iter()
            .filter(|x| x.owner == Owner::Map(MapType::Game) && !space.maps.contains_key(&x.id))
        {
            fixes.push(Fix::new(&format!("maps/{}", map.id), "the space does not supply this map; it is 0 everywhere"));
        }
        for rule in &self.rules {
            let last = *self.ancestry(rule).last().unwrap_or(&rule);
            if self
                .find(ListKind::Rules, last.get("from").text())
                .is_some()
            {
                fixes.push(Fix::new(&format!("rules/{}/from", rule.id), "the rules start from each other in a loop, which stops where it comes round"));
            }
        }
        for rule in self.rules.iter().filter(|x| x.on) {
            if !self
                .resolved(rule)
                .get("things")
                .amounts()
                .iter()
                .any(|x| x.1 > 0.0)
            {
                fixes.push(Fix::new(&format!("rules/{}/things", rule.id), "names nothing to place"));
            }
        }
        for map in &self.maps {
            if self.mixes_itself(&map.id) {
                fixes.push(Fix::new(&format!("maps/{}/maps", map.id), "the map is mixed from itself, which counts as 0"));
            }
        }
        fixes
    }

    /// What goes where in `space`: the same for the same file, space and seed, on every machine.
    pub fn place(&self, space: &Space, seed: u64) -> Placed {
        self.place_with(space, seed, &PlaceOptions::default())
    }

    /// `place` with a report, over an earlier result, or one that can be given up; then what was done is thrown away.
    pub fn place_with(&self, space: &Space, seed: u64, options: &PlaceOptions) -> Placed {
        Filler::default()
            .fill(self, space, seed, options)
            .unwrap_or_default()
    }

    fn mixes_itself(&self, id: &str) -> bool {
        let parts = |id: &str| {
            self.find(ListKind::Maps, id)
                .filter(|x| x.owner == Owner::Map(MapType::Mix))
                .map_or(vec![], |x| x.get("maps").names())
        };
        let mut seen = parts(id);
        let mut i = 0;
        while i < seen.len() {
            if seen[i] == id {
                return true;
            }
            for next in parts(&seen[i]) {
                if !seen.contains(&next) {
                    seen.push(next);
                }
            }
            i += 1;
        }
        false
    }

    /// The gathered pieces of a rule's `around`, those it names and its own.
    pub fn pieces(&self, around: &Setting) -> Vec<Piece> {
        let Setting::Around(list) = around else { return vec![] };
        list.iter()
            .filter_map(|x| match x {
                Around::Named(name) => self.find(ListKind::Gathered, name).cloned(),
                Around::Own(piece) => Some(piece.clone()),
            })
            .collect()
    }
}
