use crate::{
    Error, Result,
    ast::{ClockedFile, Name, NodeSignature, Spannable, SpannedName, UntypedFile},
    error::Warnings,
    utils::EnvHashMap,
};

mod causality;
mod clocking;
mod typing;
mod validate;

#[derive(Debug, Clone)]
pub struct FileEnv<'i> {
    nodes: EnvHashMap<Name, NodeSignature<'i>>,
}

impl Default for FileEnv<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'i> FileEnv<'i> {
    pub fn new() -> Self {
        Self {
            nodes: EnvHashMap::new(),
        }
    }

    pub fn add_node(mut self, node: NodeSignature<'i>) -> Result<Self> {
        let span = node.span();
        self.nodes.insert(*node.name(), node, |previous| {
            Error::new(format!("redeclaration of node `{}`", previous.name()), span).hint(
                format!("node `{}` previously defined here", previous.name()),
                previous.span(),
            )
        })?;
        Ok(self)
    }

    pub fn find_node(&self, name: SpannedName<'_>) -> Result<&NodeSignature<'i>> {
        self.nodes
            .get(&name)
            .ok_or_else(|| Error::new(format!("unbound node `{name}`"), name.span()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnalyzeOptions {
    pub check_init: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self { check_init: true }
    }
}

impl<'i> UntypedFile<'i> {
    pub fn analyze(
        &self,
        options: AnalyzeOptions,
    ) -> Result<(FileEnv<'i>, Warnings, ClockedFile<'i>)> {
        self.analyze_with_env(FileEnv::new(), options)
    }
    pub fn analyze_with_env(
        &self,
        env: FileEnv<'i>,
        options: AnalyzeOptions,
    ) -> Result<(FileEnv<'i>, Warnings, ClockedFile<'i>)> {
        let (env, file) = self.typed(env)?;
        let warnings = file.validate(options.check_init)?;
        file.check_causality()?;
        let file = file.clocked()?;
        Ok((env, warnings, file))
    }
}
