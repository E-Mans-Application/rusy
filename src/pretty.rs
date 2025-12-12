use std::fmt::Display;

use crate::{
    ast::{BinOp, Ident, Literal, NodeSignature, SpannedIdent, UnOp, Var},
    tast::{Function, TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
};

impl Display for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&**self, f)
    }
}

impl Display for SpannedIdent<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self.ident(), f)
    }
}

impl Display for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LitBool(val) => write!(f, "{val}"),
            Self::LitFloat(val) => write!(f, "{val}"),
            Self::LitInt(val) => write!(f, "{val}"),
        }
    }
}

impl Display for Function<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CastFloatToInt => write!(f, "{}", Self::INT_OF_REAL),
            Self::CastIntToFloat => write!(f, "{}", Self::REAL_OF_INT),
            Self::Node { call, .. } => Display::fmt(call, f),
        }
    }
}

impl Display for UnOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Minus => write!(f, "-"),
            Self::Not => write!(f, "not "),
            Self::Pre => write!(f, "pre "),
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
        }
    }
}

impl Display for TypedExprVariant<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ident(ident) => write!(f, "{ident}"),
            Self::Lit(lit) => write!(f, "{lit}"),
            Self::IfThenElse(cond, if_true, if_false) => {
                write!(f, "if {cond} then {if_true} else {if_false}")
            }
            Self::FunApp(app, args) => {
                write!(f, "{app}(")?;
                for arg in args {
                    write!(f, "{arg}")?;
                }
                write!(f, ")")
            }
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

impl Display for TypedExpr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self.variant(), f)
    }
}

impl Display for TypedEquation<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
        write!(f, " = {}", self.expr())
    }
}

impl Display for Var<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.spanned_name(), self.typ())
    }
}

impl Display for NodeSignature<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "node {}({}) returns ({});",
            self.spanned_name(),
            DisplayList {
                values: self.input_args(),
                sep: ";"
            },
            DisplayList {
                values: self.output_args(),
                sep: ";"
            }
        )
    }
}

impl Display for TypedNode<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.signature())?;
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
        for eq in self.equations() {
            writeln!(f, "{eq}")?;
        }
        writeln!(f, "tel")
    }
}

impl Display for TypedFile<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for node in self.nodes() {
            writeln!(f, "{node}\n")?;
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
