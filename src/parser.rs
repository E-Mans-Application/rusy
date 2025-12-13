use lazy_static::lazy_static;
use pest::{
    Parser, Span,
    iterators::{Pair, Pairs},
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;

use crate::{
    ast::{
        BinOp, Equation, Expr, ExprVariant, FileAst, Ident, Literal, Node, NodeItem, NodeSignature,
        ResetBlock, SpannedIdent, UnOp, Var, VarType,
    },
    error::{Error, Result},
};

#[derive(Parser, Debug)]
#[grammar = "grammar.pest"]
struct RusyParser;

lazy_static! {
    static ref PRATT_PARSER: PrattParser<Rule> = {
        PrattParser::new()
            .op(Op::infix(Rule::ARROW, Assoc::Right) | Op::infix(Rule::FBY, Assoc::Right))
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

trait IntoPairs<'i> {
    fn into_pairs(self) -> Pairs<'i, Rule>;
}
impl<'i> IntoPairs<'i> for Pairs<'i, Rule> {
    fn into_pairs(self) -> Pairs<'i, Rule> {
        self
    }
}
impl<'i> IntoPairs<'i> for Pair<'i, Rule> {
    fn into_pairs(self) -> Pairs<'i, Rule> {
        self.into_inner()
    }
}

pub trait Parse<'i>: Sized {
    const RULE: Rule;

    fn parse(input: Pair<'i, Rule>) -> Result<Self>;

    fn parse_list(input: Pairs<'i, Rule>) -> Result<Vec<Self>> {
        input.map(Self::parse).collect()
    }

    fn parse_str(input: &'i str) -> Result<Self> {
        let pairs = RusyParser::parse(Self::RULE, input)?;
        match_inner!(pairs = [Self::RULE as pair] => Self::parse(pair))
    }
}

impl<'i> Parse<'i> for Expr<'i> {
    const RULE: Rule = Rule::expr;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        fn parse_if_then_else(input: Pair<'_, Rule>) -> Result<ExprVariant<'_>> {
            match_inner!(input = [Rule::IF, _ as cond, Rule::THEN, _ as if_true, Rule::ELSE, _ as if_false] => {
               Ok(ExprVariant::if_then_else(Expr::parse(cond)?, Expr::parse(if_true)?, Expr::parse(if_false)?))
            })
        }

        fn parse_fun_call(input: Pair<'_, Rule>) -> Result<ExprVariant<'_>> {
            match_inner!(input = [Rule::ident as ident, Rule::expr_list as args] => {
                let name = SpannedIdent::parse(ident)?;
                let args = Expr::parse_list(args.into_inner())?;

                Ok(ExprVariant::FunApp(name, args))
            })
        }

        PRATT_PARSER
            .map_primary(|primary| {
                let span = primary.as_span();
                let variant = match primary.as_rule() {
                    Rule::expr_list => {
                        let exprs = Self::parse_list(primary.into_inner())?;
                        if exprs.len() == 1 {
                            return Ok(exprs.into_iter().next().unwrap());
                        } else {
                            ExprVariant::Tuple(exprs)
                        }
                    }
                    Rule::literal => Literal::parse(primary).map(ExprVariant::Lit)?,
                    Rule::ident => ExprVariant::Ident(SpannedIdent::parse(primary)?),
                    Rule::if_then_else => parse_if_then_else(primary)?,
                    Rule::fun_call => parse_fun_call(primary)?,
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };

                Ok(Self::new(variant, span))
            })
            .map_infix(|lhs, op, rhs| {
                fn aux<'i>(lhs: Expr<'i>, op: Rule, span: Span<'i>, rhs: Expr<'i>) -> Expr<'i> {
                    let op = match op {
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
                        Rule::IMPL => {
                            let lhs_span = lhs.span();
                            return aux(
                                Expr::new(ExprVariant::un_op(UnOp::Not, lhs), lhs_span),
                                Rule::OR,
                                span,
                                rhs,
                            );
                        }
                        Rule::FBY => {
                            let rhs_span = rhs.span();
                            return aux(
                                lhs,
                                Rule::ARROW,
                                span,
                                Expr::new(ExprVariant::un_op(UnOp::Pre, rhs), rhs_span),
                            );
                        }
                        rule => unreachable!("rule {rule:?} should not appar here"),
                    };

                    Expr::new(ExprVariant::bin_op(op, lhs, rhs), span)
                }

                Ok(aux(lhs?, op.as_rule(), op.as_span(), rhs?))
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

impl<'i> Parse<'i> for Equation<'i> {
    const RULE: Rule = Rule::eq;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as pattern, Rule::EQUAL as eq, _ as expr] => {
            let span = pattern.as_span();
            let lvalues = SpannedIdent::parse_list(pattern.into_inner())?;
            let expr = Expr::parse(expr)?;
            Ok(Self::new(lvalues, expr, span))
        })
    }
}

impl<'i> Parse<'i> for ResetBlock<'i> {
    const RULE: Rule = Rule::reset_block;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [Rule::RESET as rst, _ as body, Rule::EVERY, _ as every] => {
            Ok(Self::new(NodeItem::parse_list(body.into_inner())?, Expr::parse(every)?, rst.as_span()))
        })
    }
}

impl<'i> Parse<'i> for NodeItem<'i> {
    const RULE: Rule = Rule::node_body_item;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match input.as_rule() {
            Rule::eq => Equation::parse(input).map(Self::Equation),
            Rule::reset_block => ResetBlock::parse(input).map(Self::ResetBlock),
            _ => unreachable!(),
        }
    }
}

impl<'i> Parse<'i> for Node<'i> {
    const RULE: Rule = Rule::node;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [Rule::NODE, _ as name, _ as input_args, Rule::RETURNS, _ as output_args, _ as local_vars, Rule::LET, _ as body, Rule::TEL] => {
            let name = SpannedIdent::parse(name)?;

            let input_args = Var::parse_param_list(input_args.into_inner())?;
            let output_args = Var::parse_param_list(output_args.into_inner())?;

            let local_vars = local_vars.into_inner();
            let local_vars = if local_vars.is_empty() {
                vec![]
            } else {
                match_inner!(local_vars = [Rule::VAR, _ as local_vars] => {{
                    Var::parse_param_list(local_vars.into_inner())?
                }})
            };

            let signature = NodeSignature::new(name, input_args, output_args);
            let body = NodeItem::parse_list(body.into_inner())?;

            Ok(Self::new(signature, local_vars, body))
        })
    }
}

impl<'i> Parse<'i> for FileAst<'i> {
    const RULE: Rule = Rule::file;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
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

impl<'i> Var<'i> {
    fn parse_params(input: Pair<'i, Rule>) -> impl Iterator<Item = Result<Self>> {
        enum Iter<'i> {
            Ok {
                typ: VarType,
                pairs: Pairs<'i, Rule>,
            },
            Err(Error),
            Consumed,
        }
        impl<'i> Iterator for Iter<'i> {
            type Item = Result<Var<'i>>;
            fn next(&mut self) -> Option<Self::Item> {
                match self {
                    Self::Ok { typ, pairs } => {
                        let name = SpannedIdent::parse(pairs.next()?).unwrap();
                        Some(Ok(Var::new(name, *typ)))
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
            match VarType::parse(typ) {
                Ok(typ) => Iter::Ok { typ, pairs: names.into_inner() },
                Err(error) => Iter::Err(error)
            }
        })
    }

    fn parse_param_list<I>(input: Pairs<'i, Rule>) -> Result<I>
    where
        I: FromIterator<Self>,
    {
        input.flat_map(Self::parse_params).collect()
    }
}

impl<'i> Parse<'i> for VarType {
    const RULE: Rule = Rule::typ;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as typ] => {
            match typ.as_rule() {
                Rule::BOOL => Ok(Self::Bool),
                Rule::INT => Ok(Self::Int),
                Rule::REAL => Ok(Self::Float),
                _ => Err(Error::new(format!("unrecognized type: `{}`", typ.as_str()), typ.as_span()).into())
            }
        })
    }
}

impl<'i> Parse<'i> for Literal {
    const RULE: Rule = Rule::literal;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as input] => {
            match input.as_rule() {
                Rule::LIT_FALSE => Ok(Literal::LitBool(false)),
                Rule::LIT_TRUE => Ok(Literal::LitBool(true)),
                Rule::float => {
                    let parsed_float = input.as_str().parse().map_err(|_err| {
                        Error::new("invalid float literal", input.as_span())
                    })?;
                    Ok(Literal::LitFloat(parsed_float))
                }
                Rule::int => {
                    let parsed_int = input.as_str().parse().map_err(|_err| {
                        Error::new("invalid int literal", input.as_span())
                    })?;
                    Ok(Literal::LitInt(parsed_int))
                }
                rule => unreachable!("rule {rule:?} should not appear here"),
            }
        })
    }
}

impl<'i> Parse<'i> for Ident {
    const RULE: Rule = Rule::ident;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        Ok(input.as_str().into())
    }
}
impl<'i> Parse<'i> for SpannedIdent<'i> {
    const RULE: Rule = Rule::ident;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        let span = input.as_span();
        Ident::parse(input).map(|ident| Self::new(ident, span))
    }
}

#[cfg(test)]
mod tests {
    use pest::Span;

    use crate::{
        ast::{
            BinOp, Equation, Expr, ExprVariant, FileAst, Ident, Literal, Node, SpannedIdent, UnOp,
        },
        parser::Parse,
    };

    fn make_span() -> Span<'static> {
        Span::new("", 0, 0).unwrap()
    }

    fn spanned(name: impl Into<Ident>) -> SpannedIdent<'static> {
        SpannedIdent::new(name.into(), make_span())
    }

    fn make_ident_expr(ident: impl Into<Ident>) -> ExprVariant<'static> {
        ExprVariant::Ident(spanned(ident))
    }

    fn make_expr(expr: ExprVariant<'_>) -> Expr<'_> {
        Expr::new(expr, make_span())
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
                    Box::new(make_expr(make_ident_expr("x")))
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
                vec![SpannedIdent::new("x".into(), make_span())],
                make_expr(ExprVariant::BinOp(
                    BinOp::Plus,
                    Box::new(make_expr(make_ident_expr("y"))),
                    Box::new(make_expr(make_ident_expr("z")))
                )),
                make_span()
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
        FileAst::parse_str("").unwrap();
    }

    #[test]
    fn test_file_simple() {
        println!(
            "{:?}",
            FileAst::parse_str(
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
