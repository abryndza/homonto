pub struct Config {
    pub name: String,
}

impl Default for Config {
    fn default() -> Self {
        // TODO: load the name from a file
        Self {
            name: "Wrold".to_owned(),
        }
    }
}
