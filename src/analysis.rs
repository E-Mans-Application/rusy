use crate::{
    Error, Result,
    ast::{BuiltinFunction, FileAst, Function, Ident, SpannedIdent, TypedFile, TypedNode},
    builtins,
    utils::EnvHashMap,
};

mod clocking;
mod scheduling;
mod typing;
mod validate;

#[derive(Debug, Clone)]
pub struct FileEnv<'i> {
    nodes: EnvHashMap<Ident, Function<'i>>,
}

impl<'i> FileEnv<'i> {
    pub fn new() -> Result<Self> {
        Self {
            nodes: EnvHashMap::new(),
        }
        .add_builtin(builtins::int_of_real())?
        .add_builtin(builtins::real_of_int())
    }

    pub fn add_builtin(self, builtin: BuiltinFunction) -> Result<Self> {
        self.add_function(Function::Builtin(builtin))
    }

    pub fn add_node(self, node: &TypedNode<'i>) -> Result<Self> {
        self.add_function(Function::Node(node.signature().clone()))
    }

    fn add_function(mut self, function: Function<'i>) -> Result<Self> {
        let span = function.span_or_placeholder();
        self.nodes.insert(
            function.name().clone(),
            function,
            |previous| match previous {
                Function::Builtin(builtin) => Error::new(
                    format!("cannot redeclare builtin function `{}`", builtin.name()),
                    span,
                ),
                Function::Node(previous) => {
                    Error::new(format!("redeclaration of node `{}`", previous.name()), span).hint(
                        format!("node `{}` previously defined here", previous.name()),
                        previous.span(),
                    )
                }
            },
        )?;
        Ok(self)
    }

    pub fn find_app(&self, name: &SpannedIdent<'_>) -> Result<&Function<'i>> {
        self.nodes
            .get(name.ident())
            .ok_or_else(|| Error::new(format!("unbound node `{name}`"), name.span()))
    }
}

impl<'i> FileAst<'i> {
    pub fn analyze(self) -> Result<(FileEnv<'i>, TypedFile<'i>)> {
        self.analyze_with_env(FileEnv::new()?)
    }
    pub fn analyze_with_env(self, env: FileEnv<'i>) -> Result<(FileEnv<'i>, TypedFile<'i>)> {
        let (env, mut typed_file) = self.typed(env)?;
        typed_file.check_clock()?;
        typed_file.validate()?;
        let typed_file = typed_file.schedule()?;
        let typed_file = typed_file.rewrite();
        Ok((env, typed_file))
    }
}
