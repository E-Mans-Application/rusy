use std::fmt::Display;

use crate::ast::{
    BinOp, ClockedExpr, ClockedVar, Equation, Expr, ExprKind, FileAst, Literal, Node, NodeItem,
    Spanned, TypedExpr, UnOp, UntypedExpr, Var,
};

impl Display for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LitBool(val) => write!(f, "{val}"),
            Self::LitFloat(val) => write!(f, "{val}"),
            Self::LitInt(val) => write!(f, "{val}"),
        }
    }
}

impl Display for UnOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Minus => write!(f, "-"),
            Self::Not => write!(f, "not "),
            Self::Pre => write!(f, "pre "),
            Self::PrimCast(_) => unreachable!(),
        }
    }
}

impl Display for BinOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::And => write!(f, "&&"),
            Self::Arrow => write!(f, "->"),
            Self::Div => write!(f, "/"),
            Self::Eq => write!(f, "="),
            Self::Ge => write!(f, ">="),
            Self::Gt => write!(f, ">"),
            Self::Le => write!(f, "<="),
            Self::Lt => write!(f, "<"),
            Self::Minus => write!(f, "-"),
            Self::Mod => write!(f, "%"),
            Self::Mul => write!(f, "*"),
            Self::Neq => write!(f, "<>"),
            Self::Or => write!(f, "||"),
            Self::Plus => write!(f, "+"),
            Self::Impl => write!(f, "=>"),
            Self::Fby => write!(f, " fby "),
        }
    }
}

impl<Expr> Display for ExprKind<'_, Expr>
where
    Expr: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ident(ident) => write!(f, "{ident}"),
            Self::Lit(lit) => write!(f, "{lit}"),
            Self::IfThenElse(cond, if_true, if_false) => {
                write!(f, "if {cond} then {if_true} else {if_false}")
            }
            Self::NodeApp(name, args) => {
                write!(f, "{name}(")?;
                write!(
                    f,
                    "{}",
                    DisplayList {
                        values: args,
                        sep: ",",
                    }
                )?;
                write!(f, ")")
            }
            Self::Merge(clock, if_true, if_false) => {
                write!(f, "merge {clock} (true -> {if_true}) (false -> {if_false})")
            }
            Self::When(value, clock, expr) => {
                write!(f, "{expr} when {value}({clock})")
            }
            Self::UnOp(op, expr) if matches!(**op, UnOp::PrimCast(_)) => write!(f, "{op}({expr})"),
            Self::UnOp(op, expr) => {
                write!(f, "{op}{expr}")
            }
            Self::BinOp(op, lhs, rhs) => write!(f, "({lhs} {op} {rhs})"),
            Self::Tuple(tuple) => {
                write!(
                    f,
                    "({})",
                    DisplayList {
                        values: tuple,
                        sep: ","
                    }
                )
            }
        }
    }
}

impl Display for UntypedExpr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self.kind(), f)
    }
}

impl Display for TypedExpr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self.kind(), f)
    }
}

impl Display for ClockedExpr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self.kind(), f)
    }
}

impl<Expr> Equation<'_, Expr>
where
    Expr: Display,
{
    fn fmt_indent(&self, f: &mut std::fmt::Formatter<'_>, indent: usize) -> std::fmt::Result {
        write_indent(f, indent)?;
        if self.lvalues().len() > 1 {
            write!(f, "(")?;
        }
        write!(
            f,
            "{}",
            DisplayList {
                values: self.lvalues(),
                sep: ","
            }
        )?;
        if self.lvalues().len() > 1 {
            write!(f, ")")?;
        }
        writeln!(f, " = {};", self.expr())?;
        Ok(())
    }
}

impl<Expr> Display for Equation<'_, Expr>
where
    Expr: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.fmt_indent(f, 0)
    }
}

impl<Expr> NodeItem<'_, Expr>
where
    Expr: Display,
{
    fn fmt_indent(&self, f: &mut std::fmt::Formatter<'_>, indent: usize) -> std::fmt::Result {
        match self {
            Self::Equation(equation) => equation.fmt_indent(f, indent),
            Self::ResetBlock { body, condition } => {
                write_indent(f, indent)?;
                writeln!(f, "reset")?;
                for item in body {
                    item.fmt_indent(f, indent + 1)?;
                }

                write_indent(f, indent)?;
                writeln!(f, "every {condition}")?;
                Ok(())
            }
        }
    }
}

impl<Expr> Display for NodeItem<'_, Expr>
where
    Expr: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.fmt_indent(f, 0)
    }
}

impl Display for Var<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.name(), self.typ())?;
        if let Some(annot) = self.clock_annotation() {
            write!(f, "on {}({})", annot.value, annot.clock)?;
        }
        Ok(())
    }
}
impl Display for ClockedVar<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} on {}", self.name(), self.typ(), self.clock())
    }
}

impl<Var, Expr> Display for Node<'_, Var, Expr>
where
    Var: Display,
    Expr: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "node {}({}) returns ({});",
            self.name(),
            DisplayList {
                values: self.input_args(),
                sep: ";"
            },
            DisplayList {
                values: self.output_args(),
                sep: ";"
            }
        )?;
        if !self.local_vars().is_empty() {
            writeln!(
                f,
                "var {};",
                DisplayList {
                    values: self.local_vars(),
                    sep: ";"
                }
            )?;
        }
        writeln!(f, "let")?;
        for eq in self.body() {
            write!(f, "{eq}")?;
        }
        writeln!(f, "tel")
    }
}

impl<Node> Display for FileAst<Node>
where
    Node: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for node in self.nodes() {
            write!(f, "{node}\n")?;
        }
        Ok(())
    }
}

pub struct DisplayList<'a, T> {
    pub values: &'a [T],
    pub sep: &'a str,
}

impl<T: Display> Display for DisplayList<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some((head, tail)) = self.values.split_first() {
            write!(f, "{head}")?;
            for typ in tail {
                write!(f, " {} {typ}", self.sep)?;
            }
        }
        Ok(())
    }
}

impl<T: Display> Display for Spanned<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value())
    }
}

fn write_indent(f: &mut std::fmt::Formatter<'_>, indent: usize) -> std::fmt::Result {
    for _ in 0..indent {
        write!(f, "  ")?;
    }
    Ok(())
}
