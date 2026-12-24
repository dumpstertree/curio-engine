/// A named set of age and state fields, such as `dead` or `autumn`, that a game can ask for. Left out fields keep the plant's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlantState {
    pub name: String,
    pub age: Option<f32>,
    pub leafiness: Option<f32>,
    pub health: Option<f32>,
    pub season: Option<f32>,
    pub moss: Option<f32>,
}

impl PlantState {
    pub const FIELDS: [&'static str; 5] = ["age", "leafiness", "health", "season", "moss"];

    pub fn get(&self, field: &str) -> Option<f32> {
        match field {
            "age" => self.age,
            "leafiness" => self.leafiness,
            "health" => self.health,
            "season" => self.season,
            "moss" => self.moss,
            _ => None,
        }
    }

    pub fn set(&mut self, field: &str, value: Option<f32>) {
        let value = value.map(|x| x.clamp(0.0, 1.0));
        match field {
            "age" => self.age = value,
            "leafiness" => self.leafiness = value,
            "health" => self.health = value,
            "season" => self.season = value,
            "moss" => self.moss = value,
            _ => {}
        }
    }
}
