use std::collections::BTreeSet;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Synchronizer {
    Aube,
    Bun,
    Cargo,
    Deno,
    Go,
    Npm,
    Pnpm,
    Uv,
}

impl Synchronizer {
    pub const ALL: [Self; 8] = [
        Self::Aube,
        Self::Bun,
        Self::Cargo,
        Self::Deno,
        Self::Go,
        Self::Npm,
        Self::Pnpm,
        Self::Uv,
    ];

    pub const fn executable(self) -> &'static str {
        match self {
            Self::Aube => "aube",
            Self::Bun => "bun",
            Self::Cargo => "cargo",
            Self::Deno => "deno",
            Self::Go => "go",
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Uv => "uv",
        }
    }

    /// Package managers that consume the same lockfile and can stand in when this one is deselected or not on PATH.
    pub const fn drop_in_alternatives(self) -> &'static [Self] {
        match self {
            Self::Aube => &[Self::Pnpm],
            Self::Pnpm => &[Self::Aube],
            _ => &[],
        }
    }

    pub fn with_drop_in_alternatives(self) -> Vec<Self> {
        std::iter::once(self)
            .chain(self.drop_in_alternatives().iter().copied())
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Language {
    Python,
    Rust,
    TypeScript,
}

impl Language {
    pub const fn synchronizers(self) -> &'static [Synchronizer] {
        match self {
            Self::Python => &[Synchronizer::Uv],
            Self::Rust => &[Synchronizer::Cargo],
            Self::TypeScript => &[
                Synchronizer::Aube,
                Synchronizer::Bun,
                Synchronizer::Deno,
                Synchronizer::Npm,
                Synchronizer::Pnpm,
            ],
        }
    }
}

#[derive(Default)]
pub struct SelectionRequest {
    pub included: BTreeSet<Synchronizer>,
    pub excluded: BTreeSet<Synchronizer>,
}

impl SelectionRequest {
    pub fn include(&mut self, synchronizer: Synchronizer) {
        self.included.insert(synchronizer);
    }

    pub fn include_language(&mut self, language: Language) {
        self.included.extend(language.synchronizers());
    }

    pub fn exclude(&mut self, synchronizer: Synchronizer) {
        self.excluded.insert(synchronizer);
    }

    pub fn exclude_language(&mut self, language: Language) {
        self.excluded.extend(language.synchronizers());
    }

    pub fn resolve(self) -> Result<BTreeSet<Synchronizer>, SelectionError> {
        let mut selected = if self.included.is_empty() {
            Synchronizer::ALL.into_iter().collect()
        } else {
            self.included
        };
        selected.retain(|synchronizer| !self.excluded.contains(synchronizer));

        if selected.is_empty() {
            Err(SelectionError)
        } else {
            Ok(selected)
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct SelectionError;

impl fmt::Display for SelectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "no synchronizers selected; the inclusion and exclusion flags cancel each other out",
        )
    }
}

impl std::error::Error for SelectionError {}

#[cfg(test)]
mod tests {
    use super::{Language, SelectionRequest, Synchronizer};
    use std::collections::BTreeSet;

    fn set(items: impl IntoIterator<Item = Synchronizer>) -> BTreeSet<Synchronizer> {
        items.into_iter().collect()
    }

    #[test]
    fn defaults_to_every_synchronizer() {
        let selected = SelectionRequest::default().resolve().unwrap();

        assert_eq!(selected, set(Synchronizer::ALL));
    }

    #[test]
    fn any_inclusion_switches_to_opt_in_selection() {
        let selected = SelectionRequest {
            included: set([Synchronizer::Cargo, Synchronizer::Uv]),
            ..SelectionRequest::default()
        }
        .resolve()
        .unwrap();

        assert_eq!(selected, set([Synchronizer::Cargo, Synchronizer::Uv]));
    }

    #[test]
    fn exclusions_are_applied_after_inclusions() {
        let selected = SelectionRequest {
            included: set([Synchronizer::Cargo, Synchronizer::Uv]),
            excluded: set([Synchronizer::Cargo]),
        }
        .resolve()
        .unwrap();

        assert_eq!(selected, set([Synchronizer::Uv]));
    }

    #[test]
    fn excluding_every_included_synchronizer_is_an_error() {
        let result = SelectionRequest {
            included: set([Synchronizer::Cargo]),
            excluded: set([Synchronizer::Cargo]),
        }
        .resolve();

        assert!(result.is_err());
    }

    #[test]
    fn language_groups_compose_with_leaf_exclusions() {
        let mut request = SelectionRequest::default();
        request.include_language(Language::TypeScript);
        request.exclude(Synchronizer::Npm);

        let selected = request.resolve().unwrap();

        assert_eq!(
            selected,
            set([
                Synchronizer::Aube,
                Synchronizer::Bun,
                Synchronizer::Deno,
                Synchronizer::Pnpm,
            ])
        );
    }
}
