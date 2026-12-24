/// What there is to know about an object: rows for the inspector, and the values some of its fields can take.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Description {
    pub title: String,
    pub facts: Vec<(String, String)>,
    /// A field's name and what can be picked for it.
    pub choices: Vec<(String, Vec<String>)>,
}

impl Description {
    pub fn new(title: &str) -> Description {
        Description { title: title.to_string(), ..Default::default() }
    }

    pub fn fact(mut self, name: &str, value: impl ToString) -> Description {
        self.facts.push((name.to_string(), value.to_string()));
        self
    }

    pub fn choice(mut self, field: &str, values: Vec<String>) -> Description {
        self.choices.push((field.to_string(), values));
        self
    }
}
