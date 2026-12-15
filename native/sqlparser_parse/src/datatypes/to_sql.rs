use super::*;
use rustler::{Error, NifResult};
use sqlparser::ast::helpers::attached_token::AttachedToken;
use std::fmt::Write;

fn unsupported() -> Error {
    Error::Term(Box::new(result_atoms::not_implemented()))
}

impl Document {
    pub fn into_sql(self) -> NifResult<String> {
        let mut sql = String::new();
        for statement in self.statements {
            let Statement::Query(query) = statement else {
                return Err(unsupported());
            };
            if !sql.is_empty() {
                sql.push_str("; ");
            }
            write!(sql, "{}", query.into_ast()?).map_err(|_| unsupported())?;
        }
        Ok(sql)
    }
}

impl Query {
    fn into_ast(self) -> NifResult<ast::Query> {
        let order_by = if self.order_by.is_empty() {
            None
        } else {
            let expressions = self
                .order_by
                .into_iter()
                .map(|order| {
                    Ok(ast::OrderByExpr {
                        expr: order.expr.into_ast()?,
                        options: ast::OrderByOptions {
                            sort: order.asc.map(|asc| {
                                if asc {
                                    ast::OrderBySort::Asc
                                } else {
                                    ast::OrderBySort::Desc
                                }
                            }),
                            nulls_first: order.nulls_first,
                        },
                        with_fill: None,
                    })
                })
                .collect::<NifResult<_>>()?;
            Some(ast::OrderBy {
                kind: ast::OrderByKind::Expressions(expressions),
                interpolate: None,
            })
        };
        let limit_clause = if self.limit.is_none() && self.offset.is_none() {
            None
        } else {
            let offset = self
                .offset
                .map(|offset| -> NifResult<_> {
                    Ok(ast::Offset {
                        value: offset.value.into_ast()?,
                        rows: match offset.rows {
                            OffsetRows::None => ast::OffsetRows::None,
                            OffsetRows::Row => ast::OffsetRows::Row,
                            OffsetRows::Rows => ast::OffsetRows::Rows,
                        },
                    })
                })
                .transpose()?;
            Some(ast::LimitClause::LimitOffset {
                limit: self.limit.map(Expr::into_ast).transpose()?,
                offset,
                limit_by: vec![],
            })
        };
        Ok(ast::Query {
            with: None,
            body: Box::new(self.body.into_ast()?),
            order_by,
            limit_clause,
            fetch: None,
            locks: vec![],
            for_clause: None,
            settings: None,
            format_clause: None,
            pipe_operators: vec![],
        })
    }
}

impl SetExpr {
    fn into_ast(self) -> NifResult<ast::SetExpr> {
        Ok(match self {
            Self::Select(select) => ast::SetExpr::Select(Box::new(select.into_ast()?)),
            Self::Query(query) => ast::SetExpr::Query(Box::new(query.into_ast()?)),
            Self::Values(values) => ast::SetExpr::Values(ast::Values {
                explicit_row: values.explicit_row,
                value_keyword: false,
                rows: values
                    .rows
                    .into_iter()
                    .map(|row| expressions(row).map(ast::Parens::with_empty_span))
                    .collect::<NifResult<_>>()?,
            }),
            Self::SetOperation(set) => ast::SetExpr::SetOperation {
                op: match set.op {
                    SetOperator::Union => ast::SetOperator::Union,
                    SetOperator::Except => ast::SetOperator::Except,
                    SetOperator::Intersect => ast::SetOperator::Intersect,
                    SetOperator::Minus => ast::SetOperator::Minus,
                },
                set_quantifier: match set.set_quantifier {
                    SetQuantifier::All => ast::SetQuantifier::All,
                    SetQuantifier::Distinct => ast::SetQuantifier::Distinct,
                    SetQuantifier::ByName => ast::SetQuantifier::ByName,
                    SetQuantifier::AllByName => ast::SetQuantifier::AllByName,
                    SetQuantifier::DistinctByName => ast::SetQuantifier::DistinctByName,
                    SetQuantifier::None => ast::SetQuantifier::None,
                },
                left: Box::new(set.left.into_ast()?),
                right: Box::new(set.right.into_ast()?),
            },
            Self::NotImplemented(_) => return Err(unsupported()),
        })
    }
}

impl Select {
    fn into_ast(self) -> NifResult<ast::Select> {
        Ok(ast::Select {
            select_token: AttachedToken::empty(),
            optimizer_hints: vec![],
            distinct: self.distinct.then_some(ast::Distinct::Distinct),
            select_modifiers: None,
            top: None,
            top_before_distinct: false,
            projection: self
                .projection
                .into_iter()
                .map(SelectItem::into_ast)
                .collect::<NifResult<_>>()?,
            exclude: None,
            into: None,
            from: self
                .from
                .into_iter()
                .map(TableWithJoins::into_ast)
                .collect::<NifResult<_>>()?,
            lateral_views: vec![],
            prewhere: None,
            selection: self.selection.map(Expr::into_ast).transpose()?,
            connect_by: vec![],
            group_by: ast::GroupByExpr::Expressions(expressions(self.group_by)?, vec![]),
            cluster_by: vec![],
            distribute_by: vec![],
            sort_by: self
                .sort_by
                .into_iter()
                .map(|expr| {
                    Ok(ast::OrderByExpr {
                        expr: expr.into_ast()?,
                        options: Default::default(),
                        with_fill: None,
                    })
                })
                .collect::<NifResult<_>>()?,
            having: self.having.map(Expr::into_ast).transpose()?,
            named_window: vec![],
            qualify: None,
            window_before_qualify: false,
            value_table_mode: None,
            flavor: ast::SelectFlavor::Standard,
        })
    }
}

impl SelectItem {
    fn into_ast(self) -> NifResult<ast::SelectItem> {
        Ok(match self {
            Self::Wildcard(_) => ast::SelectItem::Wildcard(Default::default()),
            Self::UnnamedExpr(expr) => ast::SelectItem::UnnamedExpr(expr.into_ast()?),
            Self::ExprWithAlias(item) => ast::SelectItem::ExprWithAlias {
                expr: item.expr.into_ast()?,
                alias: item.alias.into(),
            },
            Self::NotImplemented(_) => return Err(unsupported()),
        })
    }
}

impl From<Ident> for ast::Ident {
    fn from(ident: Ident) -> Self {
        // The Elixir value already includes the identifier's delimiters and escapes.
        Self::new(ident.value)
    }
}

impl TableFactor {
    fn into_ast(self) -> NifResult<ast::TableFactor> {
        let Self::Table(table) = self else {
            return Err(unsupported());
        };
        Ok(ast::TableFactor::Table {
            name: ast::ObjectName(
                table
                    .name
                    .names
                    .into_iter()
                    .map(|name| ast::ObjectNamePart::Identifier(name.into()))
                    .collect(),
            ),
            alias: None,
            args: None,
            with_hints: vec![],
            version: None,
            with_ordinality: false,
            partitions: vec![],
            json_path: None,
            sample: None,
            index_directives: vec![],
            inheritance: None,
        })
    }
}

impl TableWithJoins {
    fn into_ast(self) -> NifResult<ast::TableWithJoins> {
        Ok(ast::TableWithJoins {
            relation: self.relation.into_ast()?,
            joins: self
                .joins
                .into_iter()
                .map(|join| {
                    Ok(ast::Join {
                        relation: join.relation.into_ast()?,
                        global: false,
                        join_operator: join.join_operator.into_ast()?,
                    })
                })
                .collect::<NifResult<_>>()?,
        })
    }
}

impl JoinOperator {
    fn into_ast(self) -> NifResult<ast::JoinOperator> {
        use ast::{JoinConstraint as Constraint, JoinOperator as Op};
        let constraint = match self.operator.constraint {
            JoinConstraintEnum::On(expr) => Constraint::On(expr.into_ast()?),
            JoinConstraintEnum::Using(names) => Constraint::Using(
                names
                    .into_iter()
                    .map(|name| ast::ObjectName::from(ast::Ident::from(name)))
                    .collect(),
            ),
            JoinConstraintEnum::Marker(marker) if marker == join_constraints_atoms::natural() => {
                Constraint::Natural
            }
            JoinConstraintEnum::Marker(marker) if marker == join_constraints_atoms::none() => {
                Constraint::None
            }
            _ => return Err(unsupported()),
        };
        Ok(match self.kind {
            JoinKind::Inner => Op::Join(constraint),
            JoinKind::LeftOuter => Op::LeftOuter(constraint),
            JoinKind::RightOuter => Op::RightOuter(constraint),
            JoinKind::FullOuter => Op::FullOuter(constraint),
            JoinKind::CrossJoin => Op::CrossJoin(constraint),
            JoinKind::LeftSemi => Op::LeftSemi(constraint),
            JoinKind::RightSemi => Op::RightSemi(constraint),
            JoinKind::LeftAnti => Op::LeftAnti(constraint),
            JoinKind::RightAnti => Op::RightAnti(constraint),
            JoinKind::CrossApply => Op::CrossApply,
            JoinKind::OuterApply => Op::OuterApply,
            JoinKind::NotImplemented => return Err(unsupported()),
        })
    }
}

fn expressions(exprs: Vec<Expr>) -> NifResult<Vec<ast::Expr>> {
    exprs.into_iter().map(Expr::into_ast).collect()
}

fn escape_char(value: String) -> Box<ast::Expr> {
    Box::new(ast::Expr::Value(
        ast::Value::SingleQuotedString(value).into(),
    ))
}

impl Expr {
    fn boxed(self) -> NifResult<Box<ast::Expr>> {
        self.into_ast().map(Box::new)
    }

    fn into_ast(self) -> NifResult<ast::Expr> {
        use ast::Expr as E;
        use type_atoms as kind;
        Ok(match self.value {
            ExprEnum::Identifier(ident) => E::Identifier(ident.into()),
            ExprEnum::CompoundIdentifier(idents) => {
                E::CompoundIdentifier(idents.into_iter().map(Into::into).collect())
            }
            ExprEnum::CompositeAccess(access) => E::CompoundFieldAccess {
                root: access.expr.boxed()?,
                access_chain: vec![ast::AccessExpr::Dot(E::Identifier(access.key.into()))],
            },
            ExprEnum::Value(value) => E::Value(
                match value {
                    Value::Number(n) => ast::Value::Number(n.value, n.long),
                    Value::Boolean(b) => ast::Value::Boolean(b.value),
                    Value::Null(_) => ast::Value::Null,
                    Value::String(s) => ast::Value::SingleQuotedString(s),
                    Value::NotImplemented(_) => return Err(unsupported()),
                }
                .into(),
            ),
            ExprEnum::BinaryOp(op) => op.into_ast()?,
            ExprEnum::UnaryOp(op) => E::UnaryOp {
                op: op.op.into_ast()?,
                expr: op.expr.boxed()?,
            },
            ExprEnum::Wrapped(expr) => match self.r#type {
                t if t == kind::is_false() => E::IsFalse(expr.boxed()?),
                t if t == kind::is_not_false() => E::IsNotFalse(expr.boxed()?),
                t if t == kind::is_true() => E::IsTrue(expr.boxed()?),
                t if t == kind::is_not_true() => E::IsNotTrue(expr.boxed()?),
                t if t == kind::is_null() => E::IsNull(expr.boxed()?),
                t if t == kind::is_not_null() => E::IsNotNull(expr.boxed()?),
                t if t == kind::is_unknown() => E::IsUnknown(expr.boxed()?),
                t if t == kind::is_not_unknown() => E::IsNotUnknown(expr.boxed()?),
                t if t == kind::nested() => E::Nested(expr.boxed()?),
                _ => return Err(unsupported()),
            },
            ExprEnum::InList(i) => E::In {
                expr: i.expr.boxed()?,
                target: ast::InTarget::List(expressions(i.list)?),
                negated: i.negated,
                global: false,
            },
            ExprEnum::InSubquery(i) => E::In {
                expr: i.expr.boxed()?,
                target: ast::InTarget::Subquery(Box::new(i.subquery.into_ast()?)),
                negated: i.negated,
                global: false,
            },
            ExprEnum::InUnnest(i) => E::In {
                expr: i.expr.boxed()?,
                target: ast::InTarget::Unnest(i.array_expr.boxed()?),
                negated: i.negated,
                global: false,
            },
            ExprEnum::Between(b) => E::Between {
                expr: b.expr.boxed()?,
                negated: b.negated,
                low: b.low.boxed()?,
                high: b.high.boxed()?,
            },
            ExprEnum::Like(l) => E::Like {
                expr: l.expr.boxed()?,
                pattern: l.pattern.boxed()?,
                negated: l.negated,
                escape_char: l.escape_char.map(escape_char),
                any: false,
            },
            ExprEnum::ILike(l) => E::ILike {
                expr: l.expr.boxed()?,
                pattern: l.pattern.boxed()?,
                negated: l.negated,
                escape_char: l.escape_char.map(escape_char),
                any: false,
            },
            ExprEnum::SimilarTo(l) => E::SimilarTo {
                expr: l.expr.boxed()?,
                pattern: l.pattern.boxed()?,
                negated: l.negated,
                escape_char: l.escape_char.map(escape_char),
            },
            ExprEnum::NotImplemented(_) => return Err(unsupported()),
        })
    }
}

impl BinaryOp {
    fn into_ast(self) -> NifResult<ast::Expr> {
        let left = self.left.boxed()?;
        let op = self.op.into_ast()?;
        let kind = self.right.r#type;
        if kind == type_atoms::any_op() || kind == type_atoms::all_op() {
            let ExprEnum::Wrapped(expr) = self.right.value else {
                return Err(unsupported());
            };
            let right = expr.boxed()?;
            return Ok(if kind == type_atoms::any_op() {
                ast::Expr::AnyOp {
                    left,
                    compare_op: op,
                    right,
                    is_some: false,
                }
            } else {
                ast::Expr::AllOp {
                    left,
                    compare_op: op,
                    right,
                }
            });
        }
        Ok(ast::Expr::BinaryOp {
            left,
            op,
            right: self.right.boxed()?,
        })
    }
}

impl BinaryOperator {
    fn into_ast(self) -> NifResult<ast::BinaryOperator> {
        use ast::BinaryOperator as Op;
        Ok(match self {
            Self::Plus => Op::Plus,
            Self::Minus => Op::Minus,
            Self::Multiply => Op::Multiply,
            Self::Divide => Op::Divide,
            Self::Modulo => Op::Modulo,
            Self::StringConcat => Op::StringConcat,
            Self::Gt => Op::Gt,
            Self::Lt => Op::Lt,
            Self::GtEq => Op::GtEq,
            Self::LtEq => Op::LtEq,
            Self::Spaceship => Op::Spaceship,
            Self::Eq => Op::Eq,
            Self::NotEq => Op::NotEq,
            Self::And => Op::And,
            Self::Or => Op::Or,
            Self::Xor => Op::Xor,
            Self::BitwiseOr => Op::BitwiseOr,
            Self::BitwiseAnd => Op::BitwiseAnd,
            Self::BitwiseXor => Op::BitwiseXor,
            Self::PGBitwiseXor => Op::PGBitwiseXor,
            Self::PGBitwiseShiftLeft => Op::PGBitwiseShiftLeft,
            Self::PGBitwiseShiftRight => Op::PGBitwiseShiftRight,
            Self::PGRegexMatch => Op::PGRegexMatch,
            Self::PGRegexIMatch => Op::PGRegexIMatch,
            Self::PGRegexNotMatch => Op::PGRegexNotMatch,
            Self::PGRegexNotIMatch => Op::PGRegexNotIMatch,
            Self::NotImplemented => return Err(unsupported()),
        })
    }
}

impl UnaryOperator {
    fn into_ast(self) -> NifResult<ast::UnaryOperator> {
        use ast::UnaryOperator as Op;
        Ok(match self {
            Self::Plus => Op::Plus,
            Self::Minus => Op::Minus,
            Self::Not => Op::Not,
            Self::PGBitwiseNot => Op::BitwiseNot,
            Self::PGSquareRoot => Op::PGSquareRoot,
            Self::PGCubeRoot => Op::PGCubeRoot,
            Self::PGPostfixFactorial => Op::PGPostfixFactorial,
            Self::PGPrefixFactorial => Op::PGPrefixFactorial,
            Self::PGAbs => Op::PGAbs,
            Self::NotImplemented => return Err(unsupported()),
        })
    }
}
