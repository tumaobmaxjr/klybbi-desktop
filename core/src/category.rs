/// The five sound groups. Each one has its own color in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Creamy,
    Thocky,
    Clacky,
    Clicky,
    Quiet,
}

impl Category {
    const ALL: [Self; 5] = [
        Self::Creamy,
        Self::Thocky,
        Self::Clacky,
        Self::Clicky,
        Self::Quiet,
    ];

    /// As it is written in a sound pack.
    pub fn name(self) -> &'static str {
        match self {
            Self::Creamy => "creamy",
            Self::Thocky => "thocky",
            Self::Clacky => "clacky",
            Self::Clicky => "clicky",
            Self::Quiet => "quiet",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.name() == name)
    }
}
