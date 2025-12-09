use lazy_static::lazy_static;
use pest::{
    Parser,
    error::ErrorVariant,
    iterators::{Pair, Pairs},
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;

use crate::ast::{BinOp, Equation, Expr, ExprVariant, File, Ident, Literal, Node, Type, UnOp, Var};

#[derive(Parser, Debug)]
#[grammar = "grammar.pest"]
struct RusyParser;

pub type Error = pest::error::Error<Rule>;
pub type Result<T> = std::result::Result<T, Box<Error>>;

lazy_static! {
    static ref PRATT_PARSER: PrattParser<Rule> = {
        PrattParser::new()
            .op(Op::infix(Rule::ARROW, Assoc::Right))
            .op(Op::infix(Rule::IMPL, Assoc::Left))
            .op(Op::infix(Rule::OR, Assoc::Left))
            .op(Op::infix(Rule::AND, Assoc::Left))
            .op(Op::infix(Rule::EQUAL, Assoc::Left)
                | Op::infix(Rule::NEQ, Assoc::Left)
                | Op::infix(Rule::GT, Assoc::Left)
                | Op::infix(Rule::GE, Assoc::Left)
                | Op::infix(Rule::LT, Assoc::Left)
                | Op::infix(Rule::LE, Assoc::Left))
            .op(Op::infix(Rule::PLUS, Assoc::Left) | Op::infix(Rule::MINUS, Assoc::Left))
            .op(Op::infix(Rule::MUL, Assoc::Left)
                | Op::infix(Rule::DIV, Assoc::Left)
                | Op::infix(Rule::MOD, Assoc::Left))
            .op(Op::prefix(Rule::UMINUS))
            .op(Op::prefix(Rule::NOT) | Op::prefix(Rule::PRE))
    };
}

macro_rules! match_inner_impl {
    ($pairs: ident = [$(,)?] => $body: expr) => {{
        assert_eq!($pairs.next(), None);
        $body
    }};
    ($pairs: ident = [_ as $name: ident $(, $($cont: tt)*)?] => $body: expr) => {{
        let $name = $pairs.next().unwrap();
        match_inner!($pairs = [$($($cont)*)?] => $body)
    }};
    ($pairs: ident = [$rule: path $(, $($cont: tt)*)?] => $body: expr) => {
        match_inner!($pairs = [$rule as _ignored $(, $($cont)*)?] => $body)
    };
    ($pairs: ident = [$rule: path as $name: ident $(, $($cont: tt)*)?] => $body: expr) => {{
        let $name = $pairs.next().unwrap();
        assert_eq!($name.as_rule(), $rule);
        match_inner!($pairs = [$($($cont)*)?] => $body)
    }};
}
macro_rules! match_inner {
    ($pairs: ident = [$($t :tt)*] => $body: expr) => {{
        let mut __pairs = $pairs.into_pairs();
        match_inner_impl!(__pairs = [$($t)*] => $body)
    }};
}

trait IntoPairs<'a> {
    fn into_pairs(self) -> Pairs<'a, Rule>;
}
impl<'a> IntoPairs<'a> for Pairs<'a, Rule> {
    fn into_pairs(self) -> Pairs<'a, Rule> {
        self
    }
}
impl<'a> IntoPairs<'a> for Pair<'a, Rule> {
    fn into_pairs(self) -> Pairs<'a, Rule> {
        self.into_inner()
    }
}

pub trait Parse<'a>: Sized {
    const RULE: Rule;

    fn parse(input: Pair<'a, Rule>) -> Result<Self>;

    fn parse_list(input: Pairs<'a, Rule>) -> Result<Vec<Self>> {
        input.map(Self::parse).collect()
    }

    fn parse_str(input: &'a str) -> Result<Self> {
        let pairs = RusyParser::parse(Self::RULE, input)?;
        match_inner!(pairs = [Self::RULE as pair] => Self::parse(pair))
    }
}

impl<'a> Parse<'a> for Expr<'a> {
    const RULE: Rule = Rule::expr;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        fn parse_if_then_else(input: Pair<'_, Rule>) -> Result<ExprVariant<'_>> {
            match_inner!(input = [Rule::IF, _ as cond, Rule::THEN, _ as if_true, Rule::ELSE, _ as if_false] => {
               Ok(ExprVariant::if_then_else(Expr::parse(cond)?, Expr::parse(if_true)?, Expr::parse(if_false)?))
            })
        }

        fn parse_fun_call(input: Pair<'_, Rule>) -> Result<ExprVariant<'_>> {
            match_inner!(input = [Rule::ident as ident, Rule::expr_list as args] => {
                let name = Ident::parse(ident)?;
                let args = Expr::parse_list(args.into_inner())?;

                Ok(ExprVariant::FunApp(name, args))
            })
        }

        PRATT_PARSER
            .map_primary(|primary| {
                let span = primary.as_span();
                let variant = match primary.as_rule() {
                    Rule::expr => return Self::parse(primary),
                    Rule::literal => Literal::parse(primary).map(ExprVariant::Lit),
                    Rule::ident => Ok(ExprVariant::Ident(primary.as_str().to_owned())),
                    Rule::if_then_else => parse_if_then_else(primary),
                    Rule::fun_call => parse_fun_call(primary),
                    Rule::tuple => Expr::parse_list(primary.into_inner()).map(ExprVariant::Tuple),
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };

                Ok(Self::new(variant?, span))
            })
            .map_infix(|lhs, op, rhs| {
                let span = op.as_span();
                let op = match op.as_rule() {
                    Rule::PLUS => BinOp::Plus,
                    Rule::MINUS => BinOp::Minus,
                    Rule::MUL => BinOp::Mul,
                    Rule::DIV => BinOp::Div,
                    Rule::GT => BinOp::Gt,
                    Rule::GE => BinOp::Ge,
                    Rule::LT => BinOp::Lt,
                    Rule::LE => BinOp::Le,
                    Rule::EQUAL => BinOp::Eq,
                    Rule::NEQ => BinOp::Neq,
                    Rule::AND => BinOp::And,
                    Rule::OR => BinOp::Or,
                    Rule::MOD => BinOp::Mod,
                    Rule::ARROW => BinOp::Arrow,
                    Rule::FBY => BinOp::Fby,
                    Rule::IMPL => BinOp::Impl,
                    rule => unreachable!("rule {rule:?} should not appar here"),
                };

                Ok(Self::new(ExprVariant::bin_op(op, lhs?, rhs?), span))
            })
            .map_prefix(|op, e| {
                let span = op.as_span();
                let op = match op.as_rule() {
                    Rule::UMINUS => UnOp::Minus,
                    Rule::NOT => UnOp::Not,
                    Rule::PRE => UnOp::Pre,
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };

                Ok(Self::new(ExprVariant::un_op(op, e?), span))
            })
            .parse(input.into_inner())
    }
}

impl<'a> Parse<'a> for Equation<'a> {
    const RULE: Rule = Rule::eq;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        match_inner!(input = [_ as pattern, Rule::EQUAL as eq, _ as expr] => {
            let lvalues = Ident::parse_list(pattern.into_inner())?;
            let expr = Expr::parse(expr)?;
            Ok(Self::new(lvalues, expr, eq.as_span()))
        })
    }
}

impl<'a> Parse<'a> for Node<'a> {
    const RULE: Rule = Rule::node;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        match_inner!(input = [Rule::NODE, _ as name, _ as input_args, Rule::RETURNS, _ as output_args, _ as local_vars, Rule::LET, _ as body, Rule::TEL] => {
            let span = name.as_span();
            let name = Ident::parse(name)?;
            let input_args = Var::parse_param_list(input_args.into_inner())?;
            let output_args = Var::parse_param_list(output_args.into_inner())?;

            let local_vars = local_vars.into_inner();
            let local_vars = if local_vars.is_empty() {
                vec![]
            } else {
                match_inner!(local_vars = [Rule::VAR, _ as local_vars] => {{
                    Var::parse_param_list(Pairs::single(local_vars))?
                }})
            };
            let body = Equation::parse_list(body.into_inner())?;

            Ok(Self::new(name, input_args, output_args, local_vars, body, span))
        })
    }
}

impl<'a> Parse<'a> for File<'a> {
    const RULE: Rule = Rule::file;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        input
            .into_inner()
            .filter_map(|pair| match pair.as_rule() {
                Rule::EOI => None,
                _ => Some(Node::parse(pair)),
            })
            .collect::<Result<Vec<_>>>()
            .map(Self::new)
    }
}

impl<'a> Var<'a> {
    fn parse_params(input: Pair<'a, Rule>) -> impl Iterator<Item = Result<Self>> {
        enum Iter<'a> {
            Ok(Type, Pairs<'a, Rule>),
            Err(Box<Error>),
            Consumed,
        }
        impl<'a> Iterator for Iter<'a> {
            type Item = Result<Var<'a>>;
            fn next(&mut self) -> Option<Self::Item> {
                match self {
                    Self::Ok(typ, pairs) => {
                        let name = pairs.next()?;
                        Some(Ok(Var::new(name.as_str().to_owned(), *typ, name.as_span())))
                    }
                    Self::Err(_) => match std::mem::replace(self, Self::Consumed) {
                        Self::Err(error) => Some(Err(error)),
                        _ => unreachable!(),
                    },
                    Self::Consumed => None,
                }
            }
        }

        match_inner!(input = [_ as names, _ as typ] => {
            match Type::parse(typ) {
                Ok(typ) => Iter::Ok(typ, names.into_inner()),
                Err(error) => Iter::Err(error)
            }
        })
    }

    fn parse_param_list(input: Pairs<'a, Rule>) -> Result<Vec<Self>> {
        input.flat_map(Self::parse_params).collect()
    }
}

impl<'a> Parse<'a> for Type {
    const RULE: Rule = Rule::typ;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        match_inner!(input = [_ as typ] => {
            match typ.as_rule() {
                Rule::BOOL => Ok(Self::TBool),
                Rule::INT => Ok(Self::TInt),
                Rule::REAL => Ok(Self::TFloat),
                _ => {
                    Err(Error::new_from_span(
                        ErrorVariant::CustomError {
                            message: format!("unrecognized type: {}", typ.as_str()),
                        },
                        typ.as_span(),
                    ).into())
                }
            }
        })
    }
}

impl<'a> Parse<'a> for Literal {
    const RULE: Rule = Rule::literal;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        match_inner!(input = [_ as input] => {
            match input.as_rule() {
                Rule::LIT_FALSE => Ok(Literal::LitBool(false)),
                Rule::LIT_TRUE => Ok(Literal::LitBool(true)),
                Rule::float => {
                    let parsed_float = input.as_str().parse().map_err(|_err| {
                        Error::new_from_span(
                            ErrorVariant::CustomError {
                                message: "invalid float literal".to_owned(),
                            },
                            input.as_span(),
                        )
                    })?;
                    Ok(Literal::LitFloat(parsed_float))
                }
                Rule::int => {
                    let parsed_int = input.as_str().parse().map_err(|_err| {
                        Error::new_from_span(
                            ErrorVariant::CustomError {
                                message: "invalid int literal".to_owned(),
                            },
                            input.as_span(),
                        )
                    })?;
                    Ok(Literal::LitInt(parsed_int))
                }
                rule => unreachable!("rule {rule:?} should not appear here"),
            }
        })
    }
}

impl<'a> Parse<'a> for Ident {
    const RULE: Rule = Rule::ident;

    fn parse(input: Pair<'a, Rule>) -> Result<Self> {
        Ok(input.as_str().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use pest::Span;

    use crate::{
        ast::{BinOp, Equation, Expr, ExprVariant, File, Literal, Node, UnOp},
        parser::Parse,
    };

    fn make_expr(expr: ExprVariant<'_>) -> Expr<'_> {
        Expr::new(expr, Span::new("", 0, 0).unwrap())
    }

    #[test]
    fn test_expr_simple() {
        let expr = Expr::parse_str("pre x + 1").unwrap();
        assert_eq!(
            expr,
            make_expr(ExprVariant::BinOp(
                BinOp::Plus,
                Box::new(make_expr(ExprVariant::UnOp(
                    UnOp::Pre,
                    Box::new(make_expr(ExprVariant::Ident("x".to_owned())))
                ))),
                Box::new(make_expr(ExprVariant::Lit(Literal::LitInt(1))))
            ))
        );
    }

    #[test]
    fn test_eq_simple() {
        let eq = Equation::parse_str("x = y + z;").unwrap();
        assert_eq!(
            eq,
            Equation::new(
                vec!["x".to_owned()],
                make_expr(ExprVariant::BinOp(
                    BinOp::Plus,
                    Box::new(make_expr(ExprVariant::Ident("y".to_owned()))),
                    Box::new(make_expr(ExprVariant::Ident("z".to_owned())))
                )),
                Span::new("", 0, 0).unwrap()
            )
        );
    }

    #[test]
    fn test_node_simple() {
        println!(
            "{:?}",
            Node::parse_str(
                "
            node check (x: bool) returns (OK: bool);
            var n1, n2: int;
            let
            n2 = 1 -> pre n2 + 1;
            OK = (n1 + 1) = n2;
            tel"
                .trim(),
            )
            .unwrap()
        );
    }

    #[test]
    fn test_file_empty() {
        File::parse_str("").unwrap();
    }

    #[test]
    fn test_file_simple() {
        println!(
            "{:?}",
            File::parse_str(
                "
            node check (x: bool) returns (OK: bool);
            var n1, n2: int;
            let
            n2 = 1 -> pre n2 + 1;
            OK = (n1 + 1) = n2;
            tel",
            )
            .unwrap()
        );
    }
}
