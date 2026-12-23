use std::path::Path;
#[derive(Default)]
pub struct Filter {
    pub category: Option<usize>,
    pub risk: Option<usize>,
    pub minimum: u64,
}
impl Filter {
    pub fn accept(&self, category: usize, bytes: u64, risk: usize, excluded: bool) -> bool {
        !excluded
            && self.category.is_none_or(|v| v == category)
            && self.risk.is_none_or(|v| v == risk)
            && bytes >= self.minimum
    }
}
pub fn stack(path: &Path) -> Option<&'static str> {
    match path.file_name()?.to_str()? {
        "package.json" => Some("JS / TS"),
        "Cargo.toml" => Some("Rust"),
        "go.mod" => Some("Go"),
        "pom.xml" => Some("Maven"),
        "build.gradle" | "build.gradle.kts" => Some("Gradle"),
        "composer.json" => Some("PHP"),
        "pyproject.toml" | "requirements.txt" | "setup.py" => Some("Python"),
        s if s.ends_with(".csproj") => Some(".NET"),
        _ => None,
    }
}
