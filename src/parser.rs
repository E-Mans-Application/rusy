use lazy_static::lazy_static;
use pest::{
    Parser,
    iterators::{Pair, Pairs},
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;

use crate::{
    ast::{
        BinOp, ClockAnnotation, Equation, ExprKind, Literal, Name, Node, NodeItem, Spannable,
        Spanned, SpannedName, UnOp, UntypedEquation, UntypedExpr, UntypedExprKind, UntypedFile,
        UntypedNode, UntypedNodeItem, Var, VarType, merge_spans,
    },
    error::{Error, Result},
};

#[derive(Parser, Debug)]
#[grammar = "grammar.pest"]
struct RusyParser;

lazy_static! {
    static ref PRATT_PARSER: PrattParser<Rule> = {
        // All operators must be specified here.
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
            .op(Op::postfix(Rule::when_clause))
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

impl<'i> Parse<'i> for UntypedExpr<'i> {
    const RULE: Rule = Rule::expr;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        fn parse_if_then_else(input: Pair<'_, Rule>) -> Result<UntypedExprKind<'_>> {
            match_inner!(input = [Rule::IF, _ as cond, Rule::THEN, _ as if_true, Rule::ELSE, _ as if_false] => {
               Ok(ExprKind::if_then_else(UntypedExpr::parse(cond)?, UntypedExpr::parse(if_true)?, UntypedExpr::parse(if_false)?))
            })
        }

        fn parse_fun_call(input: Pair<'_, Rule>) -> Result<UntypedExprKind<'_>> {
            match_inner!(input = [Rule::ident as ident, Rule::maybe_expr_list as args] => {
                let name = SpannedName::parse(ident)?;
                let args = UntypedExpr::parse_list(args.into_inner())?;

                Ok(ExprKind::NodeApp(name, args))
            })
        }

        fn parse_merge(input: Pair<'_, Rule>) -> Result<UntypedExprKind<'_>> {
            match_inner!(input = [Rule::MERGE, Rule::ident as ident, Rule::merge_branches as branches] => {
                let clock = SpannedName::parse(ident)?;
                let MergeBranches { if_true, if_false } = MergeBranches::parse(branches)?;
                Ok(ExprKind::merge(clock, if_true, if_false))
            })
        }

        fn parse_typ_cast(input: Pair<'_, Rule>) -> Result<UntypedExprKind<'_>> {
            match_inner!(input = [_ as typ, _ as expr] => {
                let op = Spanned::<VarType>::parse(typ)?.map(UnOp::PrimCast);
                let expr = UntypedExpr::parse(expr)?;
                Ok(ExprKind::un_op(op, expr))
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
                            ExprKind::Tuple(exprs)
                        }
                    }
                    Rule::literal => Literal::parse(primary).map(ExprKind::Lit)?,
                    Rule::ident => ExprKind::Ident(SpannedName::parse(primary)?),
                    Rule::if_then_else => parse_if_then_else(primary)?,
                    Rule::typ_cast => parse_typ_cast(primary)?,
                    Rule::fun_call => parse_fun_call(primary)?,
                    Rule::merge_expr => parse_merge(primary)?,
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };

                Ok(Self::new(variant, span))
            })
            .map_infix(|lhs, op, rhs| {
                let (lhs, rhs) = (lhs?, rhs?);
                let op_span = op.as_span();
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
                    Rule::IMPL => BinOp::Impl,
                    Rule::FBY => BinOp::Fby,
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };

                let full_span = merge_spans(lhs.span(), rhs.span()).unwrap_or(op_span);

                Ok(UntypedExpr::new(
                    ExprKind::bin_op(Spanned::new(op, op_span), lhs, rhs),
                    full_span,
                ))
            })
            .map_prefix(|op, e| {
                let e = e?;

                let op_span = op.as_span();
                let op = match op.as_rule() {
                    Rule::UMINUS => UnOp::Minus,
                    Rule::NOT => UnOp::Not,
                    Rule::PRE => UnOp::Pre,
                    rule => unreachable!("rule {rule:?} should not appear here"),
                };
                let full_span = merge_spans(op_span, e.span()).unwrap_or(op_span);

                Ok(Self::new(
                    ExprKind::un_op(Spanned::new(op, op_span), e),
                    full_span,
                ))
            })
            .map_postfix(|expr, when| {
                let expr = expr?;
                let expr_span = expr.span();
                let when_span = when.as_span();
                let clock = match_inner!(when = [_ as modifier, _ as clause] => {
                    match modifier.as_rule() {
                        Rule::WHEN => ClockAnnotation::parse(clause)?,
                        Rule::WHENOT => ClockAnnotation { value: false, clock: SpannedName::parse(clause)? },
                        _ => unreachable!()
                    }
                });
                let span = merge_spans(expr_span, when_span).unwrap_or(expr_span);
                Ok(UntypedExpr::new(ExprKind::when(clock.value, clock.clock, expr), span))
            })
            .parse(input.into_inner())
    }
}

struct MergeBranches<'i> {
    if_true: UntypedExpr<'i>,
    if_false: UntypedExpr<'i>,
}

impl<'i> MergeBranches<'i> {
    fn parse_named(branch1: Pair<'i, Rule>, branch2: Pair<'i, Rule>) -> Result<Self> {
        let (val1, expr1) = match_inner!(branch1 = [_ as guard, _ as branch] => {
            (guard.as_rule(), UntypedExpr::parse(branch)?)
        });
        let (span, val2, expr2) = match_inner!(branch2 = [_ as guard, _ as branch] => {
            (guard.as_span(), guard.as_rule(), UntypedExpr::parse(branch)?)
        });

        match (val1, val2) {
            (Rule::LIT_TRUE, Rule::LIT_FALSE) => Ok(Self {
                if_true: expr1,
                if_false: expr2,
            }),
            (Rule::LIT_FALSE, Rule::LIT_TRUE) => Ok(Self {
                if_true: expr2,
                if_false: expr1,
            }),
            (Rule::LIT_FALSE, Rule::LIT_FALSE) => Err(Error::new("duplicate branch `false`", span)),
            (Rule::LIT_TRUE, Rule::LIT_TRUE) => Err(Error::new("duplicate branch `true`", span)),
            _ => unreachable!(),
        }
    }
}

impl<'i> Parse<'i> for MergeBranches<'i> {
    const RULE: Rule = Rule::merge_branches;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as branch1, _ as branch2] => {
            assert_eq!(branch1.as_rule(), branch2.as_rule());
            match branch1.as_rule() {
                Rule::merge_branch_named => Self::parse_named(branch1, branch2),
                Rule::merge_branch_unnamed => {
                    let if_true = UntypedExpr::parse(branch1.into_inner().next().unwrap())?;
                    let if_false = UntypedExpr::parse(branch2.into_inner().next().unwrap())?;
                    Ok(Self{if_true, if_false})
                }
                _ => unreachable!(),
            }
        })
    }
}

impl<'i> Parse<'i> for UntypedEquation<'i> {
    const RULE: Rule = Rule::eq;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as pattern, Rule::EQUAL as eq, _ as expr] => {
            let span = pattern.as_span();
            let lvalues = SpannedName::parse_list(pattern.into_inner())?;
            let expr = UntypedExpr::parse(expr)?;
            Ok(Self::new(lvalues, expr, span))
        })
    }
}

impl<'i> Parse<'i> for UntypedNodeItem<'i> {
    const RULE: Rule = Rule::definition;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        fn parse_reset_block(input: Pair<'_, Rule>) -> Result<UntypedNodeItem<'_>> {
            match_inner!(input = [Rule::RESET as rst, _ as body, Rule::EVERY, _ as every] => {
                Ok(UntypedNodeItem::ResetBlock { body: NodeItem::parse_list(body.into_inner())?, condition: UntypedExpr::parse(every)? })
            })
        }

        match input.as_rule() {
            Rule::eq => Equation::parse(input).map(Self::Equation),
            Rule::reset_block => parse_reset_block(input),
            Rule::automaton => Err(Error::new(
                "automata are not supported yet",
                input.as_span(),
            )),
            _ => unreachable!(),
        }
    }
}

impl<'i> Parse<'i> for UntypedNode<'i> {
    const RULE: Rule = Rule::node;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [Rule::NODE, _ as name, _ as input_args, Rule::RETURNS, _ as output_args, _ as local_vars, Rule::LET, _ as body, Rule::TEL] => {
            let name = SpannedName::parse(name)?;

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

            let body = NodeItem::parse_list(body.into_inner())?;

            Ok(Self::new(name, input_args, output_args, local_vars, body))
        })
    }
}

impl<'i> Parse<'i> for UntypedFile<'i> {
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
                clock: Option<ClockAnnotation<'i>>,
                pairs: Pairs<'i, Rule>,
            },
            Err(Error),
            Consumed,
        }
        impl<'i> Iterator for Iter<'i> {
            type Item = Result<Var<'i>>;
            fn next(&mut self) -> Option<Self::Item> {
                match self {
                    Self::Ok { typ, clock, pairs } => {
                        let name = SpannedName::parse(pairs.next()?).unwrap();
                        Some(Ok(Var::new(name, *typ, *clock)))
                    }
                    Self::Err(_) => match std::mem::replace(self, Self::Consumed) {
                        Self::Err(error) => Some(Err(error)),
                        _ => unreachable!(),
                    },
                    Self::Consumed => None,
                }
            }
        }

        match_inner!(input = [_ as names, Rule::var_sig as sig] => {
            let sig = sig.into_inner();
            let typ =  sig.find_first_tagged("typ").unwrap();
            let clock = sig.find_first_tagged("clk");
            match (VarType::parse(typ), clock.map_or(Ok(None), |clock| ClockAnnotation::parse(clock).map(Some))) {
                (Ok(typ), Ok(clock)) => Iter::Ok { typ, clock, pairs: names.into_inner() },
                (Err(error), _) | (_, Err(error)) => Iter::Err(error)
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
                _ => Err(Error::new(format!("unrecognized type: `{}`", typ.as_str()), typ.as_span()))
            }
        })
    }
}

impl<'i> Parse<'i> for ClockAnnotation<'i> {
    const RULE: Rule = Rule::clock_expr;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        match_inner!(input = [_ as clause] => {
            let rule = clause.as_rule();
            let id = Spanned::parse(clause.into_inner().find_first_tagged("id").unwrap())?;
            match rule {
                 Rule::pos_clock_expr => Ok(ClockAnnotation {
                     value: true,
                     clock: id,
                 }),
                 Rule::neg_clock_expr => Ok(ClockAnnotation {
                     value: false,
                     clock: id,
                 }),
                 _ => unreachable!(),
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

impl<'i> Parse<'i> for Name {
    const RULE: Rule = Rule::ident;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        Ok(input.as_str().into())
    }
}
impl<'i, T> Parse<'i> for Spanned<'i, T>
where
    T: Parse<'i>,
{
    const RULE: Rule = T::RULE;

    fn parse(input: Pair<'i, Rule>) -> Result<Self> {
        let span = input.as_span();
        T::parse(input).map(|value| Self::new(value, span))
    }
}

#[cfg(test)]
mod tests {
    use pest::{Parser, Span};

    use crate::{
        ast::{
            BinOp, Equation, ExprKind, FileAst, Literal, Name, Node, Spanned, SpannedName, UnOp,
            UntypedExpr, UntypedExprKind,
        },
        parser::Parse,
    };

    fn make_span() -> Span<'static> {
        Span::new("", 0, 0).unwrap()
    }

    fn spanned<T>(value: impl Into<T>) -> Spanned<'static, T> {
        Spanned::new(value.into(), make_span())
    }

    fn make_ident_expr(ident: impl Into<Name>) -> UntypedExprKind<'static> {
        ExprKind::Ident(spanned(ident))
    }

    fn make_expr(expr: UntypedExprKind<'_>) -> UntypedExpr<'_> {
        UntypedExpr::new(expr, make_span())
    }

    #[test]
    fn test_expr_simple() {
        let expr = UntypedExpr::parse_str("pre x + 1").unwrap();
        assert_eq!(
            expr,
            make_expr(ExprKind::BinOp(
                spanned(BinOp::Plus),
                Box::new(make_expr(ExprKind::UnOp(
                    spanned(UnOp::Pre),
                    Box::new(make_expr(make_ident_expr("x")))
                ))),
                Box::new(make_expr(ExprKind::Lit(Literal::LitInt(1))))
            ))
        );
    }

    #[test]
    fn test_eq_simple() {
        let eq = Equation::parse_str("x = y + z;").unwrap();
        assert_eq!(
            eq,
            Equation::new(
                vec![SpannedName::new("x".into(), make_span())],
                make_expr(ExprKind::BinOp(
                    spanned(BinOp::Plus),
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

    #[test]
    fn test_clock() {
        let e = super::RusyParser::parse(super::Rule::clock_expr, "x")
            .unwrap()
            .next()
            .unwrap()
            .into_inner()
            .next()
            .unwrap()
            .into_inner()
            .find_first_tagged("id");

        println!("{e:?}",);
    }
}
