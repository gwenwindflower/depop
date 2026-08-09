#[derive(Debug, Eq, PartialEq)]
pub struct CommandSpec {
    pub label: &'static str,
    pub program: &'static str,
    pub args: Vec<&'static str>,
}

impl CommandSpec {
    pub fn new(
        label: &'static str,
        program: &'static str,
        args: impl IntoIterator<Item = &'static str>,
    ) -> Self {
        Self {
            label,
            program,
            args: args.into_iter().collect(),
        }
    }

    pub fn display(&self) -> String {
        std::iter::once(self.program)
            .chain(self.args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ")
    }
}
