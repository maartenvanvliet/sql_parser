use rustler::types::atom::Atom;
use rustler::{NifStruct, NifTaggedEnum, NifUntaggedEnum};
use sqlparser::ast;

mod to_sql;

mod type_atoms {
    rustler::atoms! {
        value,
        unary_op,
        binary_op,
        nested,
        all_op,
        any_op,
        is_unknown,
        is_not_unknown,
        is_null,
        is_not_null,
        is_true,
        is_not_true,
        is_false,
        is_not_false,
        in_list,
        in_subquery,
        in_unnest,
        between,
        like,
        ilike,
        similar_to,
        identifier,
        compound_identifier,
        composite_access

    }
}

mod result_atoms {
    rustler::atoms! {
        not_implemented
    }
}
#[derive(NifStruct)]
// #[rustler(encode)]
#[module = "SqlParser.Document"]
pub struct Document {
    pub statements: Vec<Statement>,
}
impl Document {
    pub fn new(statements: Vec<ast::Statement>) -> Self {
        Self {
            statements: statements
                .into_iter()
                .map(|statement| match statement {
                    ast::Statement::Query(query) => Statement::Query(Query::new(*query)),
                    _ => Statement::NotImplemented(result_atoms::not_implemented()),
                })
                .collect(),
        }
    }
}

#[derive(NifStruct)]
#[module = "SqlParser.Values"]
#[derive(Clone)]
pub struct Values {
    explicit_row: bool,
    rows: Vec<Vec<Expr>>,
}
#[derive(NifTaggedEnum, Clone)]
pub enum SetOperator {
    Union,
    Except,
    Intersect,
    Minus,
}
#[derive(NifTaggedEnum, Clone)]
pub enum SetQuantifier {
    All,
    Distinct,
    ByName,
    AllByName,
    DistinctByName,
    None,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.SetOperation"]
#[derive(Clone)]
pub struct SetOperation {
    op: SetOperator,
    set_quantifier: SetQuantifier,
    left: Box<SetExpr>,
    right: Box<SetExpr>,
}

#[derive(Clone, NifUntaggedEnum)]
// #[rustler(encode)]
pub enum SetExpr {
    Select(Select),
    Query(Box<Query>),
    Values(Values),
    SetOperation(SetOperation),
    // Insert(Statement),
    NotImplemented(Atom),
}

#[derive(NifStruct)]
#[module = "SqlParser.Wildcard"]
#[derive(Clone)]
pub struct Wildcard {}
impl Wildcard {
    pub fn new() -> Self {
        Self {}
    }
}

impl Default for Wildcard {
    fn default() -> Self {
        Wildcard::new()
    }
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.ExprWithAlias"]
#[derive(Clone)]
pub struct ExprWithAlias {
    expr: Expr,
    alias: Ident,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.JoinConstraint"]
#[derive(Clone)]
pub struct JoinConstraint {
    constraint: JoinConstraintEnum,
    kind: Atom,
}

mod join_constraints_atoms {
    rustler::atoms! {
        on,
        using,
        natural,
        none
    }
}

#[derive(NifUntaggedEnum, Clone)]
//#[rustler(encode)]
pub enum JoinConstraintEnum {
    On(Expr),
    Using(Vec<Ident>),
    Marker(Atom),
}
impl From<ast::JoinConstraint> for JoinConstraint {
    fn from(constraint: ast::JoinConstraint) -> Self {
        use join_constraints_atoms as kind;
        match constraint {
            ast::JoinConstraint::On(expr) => Self {
                constraint: JoinConstraintEnum::On(Expr::new(expr)),
                kind: kind::on(),
            },
            ast::JoinConstraint::Using(names) => Self {
                constraint: JoinConstraintEnum::Using(names.into_iter().map(Ident::from).collect()),
                kind: kind::using(),
            },
            ast::JoinConstraint::Natural => Self {
                constraint: JoinConstraintEnum::Marker(kind::natural()),
                kind: kind::natural(),
            },
            ast::JoinConstraint::None => Self {
                constraint: JoinConstraintEnum::Marker(kind::none()),
                kind: kind::none(),
            },
            ast::JoinConstraint::UsingAlias(..) => Self {
                constraint: JoinConstraintEnum::Marker(result_atoms::not_implemented()),
                kind: result_atoms::not_implemented(),
            },
        }
    }
}

#[derive(NifStruct, Clone)]
#[module = "SqlParser.JoinOperator"]
pub struct JoinOperator {
    operator: JoinConstraint,
    kind: JoinKind,
}

#[derive(NifTaggedEnum, Clone)]
enum JoinKind {
    Inner,
    LeftOuter,
    RightOuter,
    FullOuter,
    CrossJoin,
    LeftSemi,
    RightSemi,
    LeftAnti,
    RightAnti,
    CrossApply,
    OuterApply,
    NotImplemented,
}

impl From<ast::JoinOperator> for JoinOperator {
    fn from(join: ast::JoinOperator) -> Self {
        use ast::JoinOperator as Op;
        let (kind, constraint) = match join {
            Op::Join(c) | Op::Inner(c) => (JoinKind::Inner, c),
            Op::Left(c) | Op::LeftOuter(c) => (JoinKind::LeftOuter, c),
            Op::Right(c) | Op::RightOuter(c) => (JoinKind::RightOuter, c),
            Op::FullOuter(c) => (JoinKind::FullOuter, c),
            Op::CrossJoin(c) => (JoinKind::CrossJoin, c),
            Op::LeftSemi(c) | Op::Semi(c) => (JoinKind::LeftSemi, c),
            Op::RightSemi(c) => (JoinKind::RightSemi, c),
            Op::LeftAnti(c) | Op::Anti(c) => (JoinKind::LeftAnti, c),
            Op::RightAnti(c) => (JoinKind::RightAnti, c),
            Op::CrossApply => (JoinKind::CrossApply, ast::JoinConstraint::None),
            Op::OuterApply => (JoinKind::OuterApply, ast::JoinConstraint::None),
            _ => (JoinKind::NotImplemented, ast::JoinConstraint::None),
        };
        Self {
            kind,
            operator: constraint.into(),
        }
    }
}

#[derive(NifUntaggedEnum, Clone)]
pub enum SelectItem {
    Wildcard(Wildcard),
    UnnamedExpr(Expr),
    NotImplemented(Atom),
    ExprWithAlias(ExprWithAlias), // QualifiedWildcard(ObjectName, WildcardAdditionalOptions),
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Join"]
#[derive(Clone)]
pub struct Join {
    pub relation: TableFactor,
    pub join_operator: JoinOperator,
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.TableWithJoins"]
#[derive(Clone)]
pub struct TableWithJoins {
    pub relation: TableFactor,
    pub joins: Vec<Join>,
}
impl TableWithJoins {
    fn new(ast: ast::TableWithJoins) -> Self {
        Self {
            relation: ast.relation.into(),
            joins: ast
                .joins
                .into_iter()
                .map(|j| Join {
                    join_operator: j.join_operator.into(),
                    relation: j.relation.into(),
                })
                .collect(),
        }
    }
}
#[derive(NifStruct)]
#[module = "SqlParser.Ident"]
#[derive(Clone)]
pub struct Ident {
    pub value: String,
    pub quote_style: Option<String>,
}

impl From<ast::Ident> for Ident {
    fn from(ident: ast::Ident) -> Self {
        match ident.quote_style {
            Some(quote) => Self {
                value: ident.to_string(),
                quote_style: Some(quote.to_string()),
            },
            None => Self {
                value: ident.value,
                quote_style: None,
            },
        }
    }
}

impl From<ast::ObjectName> for Ident {
    fn from(name: ast::ObjectName) -> Self {
        // USING columns are single identifiers in the Elixir AST.
        match name.0.as_slice() {
            [ast::ObjectNamePart::Identifier(ident)] => Self {
                value: ident.to_string(),
                quote_style: ident.quote_style.map(|quote| quote.to_string()),
            },
            _ => Self {
                value: name.to_string(),
                quote_style: None,
            },
        }
    }
}

#[derive(NifStruct)]
#[module = "SqlParser.ObjectName"]
#[derive(Clone)]
pub struct ObjectName {
    names: Vec<Ident>,
}

#[derive(NifUntaggedEnum, Clone)]
pub enum TableFactor {
    Table(Table),
    NotImplemented(Atom),
}

impl From<ast::TableFactor> for TableFactor {
    fn from(table_factor: ast::TableFactor) -> Self {
        match table_factor {
            ast::TableFactor::Table { name, .. } => {
                let names = name
                    .0
                    .into_iter()
                    .map(|part| match part {
                        ast::ObjectNamePart::Identifier(ident) => Some(ident.into()),
                        ast::ObjectNamePart::Function(_) => None,
                    })
                    .collect::<Option<Vec<_>>>();
                match names {
                    Some(names) => Self::Table(Table {
                        name: ObjectName { names },
                    }),
                    None => Self::NotImplemented(result_atoms::not_implemented()),
                }
            }
            _ => Self::NotImplemented(result_atoms::not_implemented()),
        }
    }
}

#[derive(NifStruct)]
#[module = "SqlParser.Table"]
#[derive(Clone)]
pub struct Table {
    name: ObjectName,
}

#[derive(NifTaggedEnum, Clone)]
pub enum BinaryOperator {
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    StringConcat,
    Gt,
    Lt,
    GtEq,
    LtEq,
    Spaceship,
    Eq,
    NotEq,
    And,
    Or,
    Xor,
    BitwiseOr,
    BitwiseAnd,
    BitwiseXor,
    PGBitwiseXor,
    PGBitwiseShiftLeft,
    PGBitwiseShiftRight,
    PGRegexMatch,
    PGRegexIMatch,
    PGRegexNotMatch,
    PGRegexNotIMatch,
    NotImplemented,
}

impl From<sqlparser::ast::BinaryOperator> for BinaryOperator {
    fn from(op: sqlparser::ast::BinaryOperator) -> Self {
        match op {
            sqlparser::ast::BinaryOperator::Plus => Self::Plus,
            sqlparser::ast::BinaryOperator::Minus => Self::Minus,
            sqlparser::ast::BinaryOperator::Multiply => Self::Multiply,
            sqlparser::ast::BinaryOperator::Divide => Self::Divide,
            sqlparser::ast::BinaryOperator::Modulo => Self::Modulo,
            sqlparser::ast::BinaryOperator::StringConcat => Self::StringConcat,
            sqlparser::ast::BinaryOperator::Gt => Self::Gt,
            sqlparser::ast::BinaryOperator::Lt => Self::Lt,
            sqlparser::ast::BinaryOperator::GtEq => Self::GtEq,
            sqlparser::ast::BinaryOperator::LtEq => Self::LtEq,
            sqlparser::ast::BinaryOperator::Spaceship => Self::Spaceship,
            sqlparser::ast::BinaryOperator::Eq => Self::Eq,
            sqlparser::ast::BinaryOperator::NotEq => Self::NotEq,
            sqlparser::ast::BinaryOperator::And => Self::And,
            sqlparser::ast::BinaryOperator::Or => Self::Or,
            sqlparser::ast::BinaryOperator::Xor => Self::Xor,
            sqlparser::ast::BinaryOperator::BitwiseOr => Self::BitwiseOr,
            sqlparser::ast::BinaryOperator::BitwiseAnd => Self::BitwiseAnd,
            sqlparser::ast::BinaryOperator::BitwiseXor => Self::BitwiseXor,
            sqlparser::ast::BinaryOperator::PGBitwiseXor => Self::PGBitwiseXor,
            sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft => Self::PGBitwiseShiftLeft,
            sqlparser::ast::BinaryOperator::PGBitwiseShiftRight => Self::PGBitwiseShiftRight,
            sqlparser::ast::BinaryOperator::PGRegexMatch => Self::PGRegexMatch,
            sqlparser::ast::BinaryOperator::PGRegexIMatch => Self::PGRegexIMatch,
            sqlparser::ast::BinaryOperator::PGRegexNotMatch => Self::PGRegexNotMatch,
            sqlparser::ast::BinaryOperator::PGRegexNotIMatch => Self::PGRegexNotIMatch,
            _ => Self::NotImplemented,
        }
    }
}

#[derive(NifTaggedEnum, Clone)]
pub enum UnaryOperator {
    Plus,
    Minus,
    Not,
    PGBitwiseNot,       //=> "~",
    PGSquareRoot,       //=> "|/",
    PGCubeRoot,         //=> "||/",
    PGPostfixFactorial, //=> "!",
    PGPrefixFactorial,  //=> "!!",
    PGAbs,              //=> "@",
    NotImplemented,
}
impl From<sqlparser::ast::UnaryOperator> for UnaryOperator {
    fn from(op: sqlparser::ast::UnaryOperator) -> Self {
        match op {
            sqlparser::ast::UnaryOperator::Plus => Self::Plus,
            sqlparser::ast::UnaryOperator::Minus => Self::Minus,
            sqlparser::ast::UnaryOperator::Not => Self::Not,
            sqlparser::ast::UnaryOperator::BitwiseNot => Self::PGBitwiseNot,
            sqlparser::ast::UnaryOperator::PGSquareRoot => Self::PGSquareRoot,
            sqlparser::ast::UnaryOperator::PGCubeRoot => Self::PGCubeRoot,
            sqlparser::ast::UnaryOperator::PGPostfixFactorial => Self::PGPostfixFactorial,
            sqlparser::ast::UnaryOperator::PGPrefixFactorial => Self::PGPrefixFactorial,
            sqlparser::ast::UnaryOperator::PGAbs => Self::PGAbs,
            _ => Self::NotImplemented,
        }
    }
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.UnaryOp"]
#[derive(Clone)]
pub struct UnaryOp {
    op: UnaryOperator,
    expr: Box<Expr>,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.CompositeAccess"]
#[derive(Clone)]
pub struct CompositeAccess {
    expr: Box<Expr>,
    key: Ident,
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[derive(Clone)]
#[module = "SqlParser.BinaryOp"]
pub struct BinaryOp {
    left: Box<Expr>,
    op: BinaryOperator,
    right: Box<Expr>,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Number"]
#[derive(Clone)]
pub struct Number {
    value: String,
    long: bool,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Boolean"]
#[derive(Clone)]
pub struct Boolean {
    value: bool,
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Null"]
#[derive(Clone)]
pub struct Null {}

#[derive(NifUntaggedEnum)]
//#[rustler(encode)]
#[derive(Clone)]
pub enum Value {
    Number(Number),
    String(String),
    Boolean(Boolean),
    Null(Null),
    NotImplemented(Atom),
}
impl From<ast::Value> for Value {
    fn from(value: ast::Value) -> Self {
        match value {
            ast::Value::Number(value, long) => Self::Number(Number { value, long }),
            ast::Value::Boolean(value) => Self::Boolean(Boolean { value }),
            ast::Value::Null => Self::Null(Null {}),
            ast::Value::Placeholder(value) => Self::String(value),
            other => match other.into_string() {
                Some(value) => Self::String(value),
                None => Self::NotImplemented(result_atoms::not_implemented()),
            },
        }
    }
}

#[derive(NifStruct, Clone)]
#[module = "SqlParser.InList"]
pub struct InList {
    expr: Box<Expr>,
    list: Vec<Expr>,
    negated: bool,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.InSubquery"]
#[derive(Clone)]
pub struct InSubquery {
    expr: Box<Expr>,
    subquery: Box<Query>,
    negated: bool,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.InUnnest"]
#[derive(Clone)]
pub struct InUnnest {
    expr: Box<Expr>,
    array_expr: Box<Expr>,
    negated: bool,
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Between"]
#[derive(Clone)]
pub struct Between {
    expr: Box<Expr>,
    negated: bool,
    low: Box<Expr>,
    high: Box<Expr>,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.SimilarTo"]
#[derive(Clone)]
pub struct SimilarTo {
    negated: bool,
    expr: Box<Expr>,
    pattern: Box<Expr>,
    escape_char: Option<String>,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.Like"]
#[derive(Clone)]
pub struct Like {
    negated: bool,
    expr: Box<Expr>,
    pattern: Box<Expr>,
    escape_char: Option<String>,
}
#[derive(NifStruct)]
//#[rustler(encode)]
#[module = "SqlParser.ILike"]
#[derive(Clone)]
pub struct ILike {
    negated: bool,
    expr: Box<Expr>,
    pattern: Box<Expr>,
    escape_char: Option<String>,
}
#[derive(NifUntaggedEnum)]
//#[rustler(encode)]
#[derive(Clone)]
pub enum ExprEnum {
    Identifier(Ident),
    CompoundIdentifier(Vec<Ident>),
    // jsonaccess
    CompositeAccess(CompositeAccess),

    UnaryOp(UnaryOp),
    // The enclosing Expr.type distinguishes predicates, parentheses and quantifiers.
    Wrapped(Box<Expr>),
    InList(InList),
    InSubquery(InSubquery),
    InUnnest(InUnnest),
    Between(Between),
    BinaryOp(BinaryOp),
    Like(Like),
    ILike(ILike),
    SimilarTo(SimilarTo),
    Value(Value),
    NotImplemented(Atom),
}
#[derive(NifStruct, Clone)]
//#[rustler(encode)]
#[module = "SqlParser.Expr"]
pub struct Expr {
    r#type: Atom,
    value: ExprEnum,
}

impl Expr {
    fn wrapped(kind: Atom, expr: ast::Expr) -> Self {
        Self {
            r#type: kind,
            value: ExprEnum::Wrapped(Box::new(Self::new(expr))),
        }
    }

    fn binary(left: ast::Expr, op: ast::BinaryOperator, right: Expr) -> Self {
        Self {
            r#type: type_atoms::binary_op(),
            value: ExprEnum::BinaryOp(BinaryOp {
                left: Box::new(Self::new(left)),
                op: op.into(),
                right: Box::new(right),
            }),
        }
    }

    fn unsupported() -> Self {
        Self {
            r#type: result_atoms::not_implemented(),
            value: ExprEnum::NotImplemented(result_atoms::not_implemented()),
        }
    }

    fn new(expr: ast::Expr) -> Self {
        use ast::Expr as E;
        use type_atoms as kind;

        match expr {
            E::Identifier(ident) => Self {
                r#type: kind::identifier(),
                value: ExprEnum::Identifier(ident.into()),
            },
            E::CompoundIdentifier(idents) => Self {
                r#type: kind::compound_identifier(),
                value: ExprEnum::CompoundIdentifier(idents.into_iter().map(Ident::from).collect()),
            },
            E::CompoundFieldAccess { root, access_chain } => {
                let mut expr = Self::new(*root);
                for access in access_chain {
                    let ast::AccessExpr::Dot(E::Identifier(key)) = access else {
                        return Self::unsupported();
                    };
                    expr = Self {
                        r#type: kind::composite_access(),
                        value: ExprEnum::CompositeAccess(CompositeAccess {
                            expr: Box::new(expr),
                            key: key.into(),
                        }),
                    };
                }
                expr
            }
            E::IsFalse(expr) => Self::wrapped(kind::is_false(), *expr),
            E::IsNotFalse(expr) => Self::wrapped(kind::is_not_false(), *expr),
            E::IsTrue(expr) => Self::wrapped(kind::is_true(), *expr),
            E::IsNotTrue(expr) => Self::wrapped(kind::is_not_true(), *expr),
            E::IsNull(expr) => Self::wrapped(kind::is_null(), *expr),
            E::IsNotNull(expr) => Self::wrapped(kind::is_not_null(), *expr),
            E::IsUnknown(expr) => Self::wrapped(kind::is_unknown(), *expr),
            E::IsNotUnknown(expr) => Self::wrapped(kind::is_not_unknown(), *expr),
            E::Nested(expr) => Self::wrapped(kind::nested(), *expr),
            E::In {
                expr,
                target,
                negated,
                ..
            } => {
                let expr = Box::new(Self::new(*expr));
                match target {
                    ast::InTarget::List(list) => Self {
                        r#type: kind::in_list(),
                        value: ExprEnum::InList(InList {
                            expr,
                            list: list.into_iter().map(Self::new).collect(),
                            negated,
                        }),
                    },
                    ast::InTarget::Subquery(query) => Self {
                        r#type: kind::in_subquery(),
                        value: ExprEnum::InSubquery(InSubquery {
                            expr,
                            subquery: Box::new(Query::new(*query)),
                            negated,
                        }),
                    },
                    ast::InTarget::Unnest(array) => Self {
                        r#type: kind::in_unnest(),
                        value: ExprEnum::InUnnest(InUnnest {
                            expr,
                            array_expr: Box::new(Self::new(*array)),
                            negated,
                        }),
                    },
                    ast::InTarget::Table { .. } => Self::unsupported(),
                }
            }
            E::Between {
                expr,
                negated,
                low,
                high,
            } => Self {
                r#type: kind::between(),
                value: ExprEnum::Between(Between {
                    expr: Box::new(Self::new(*expr)),
                    negated,
                    low: Box::new(Self::new(*low)),
                    high: Box::new(Self::new(*high)),
                }),
            },
            E::BinaryOp { left, op, right } => Self::binary(*left, op, Self::new(*right)),
            // Keep the quantifier on the right operand in the Elixir AST.
            E::AnyOp {
                left,
                compare_op,
                right,
                ..
            } => Self::binary(*left, compare_op, Self::wrapped(kind::any_op(), *right)),
            E::AllOp {
                left,
                compare_op,
                right,
            } => Self::binary(*left, compare_op, Self::wrapped(kind::all_op(), *right)),
            E::Like {
                negated,
                expr,
                pattern,
                escape_char,
                any: false,
            } => Self {
                r#type: kind::like(),
                value: ExprEnum::Like(Like {
                    expr: Box::new(Self::new(*expr)),
                    negated,
                    pattern: Box::new(Self::new(*pattern)),
                    escape_char: escape_char.map(|e| escape_string(*e)),
                }),
            },
            E::ILike {
                negated,
                expr,
                pattern,
                escape_char,
                any: false,
            } => Self {
                r#type: kind::ilike(),
                value: ExprEnum::ILike(ILike {
                    expr: Box::new(Self::new(*expr)),
                    negated,
                    pattern: Box::new(Self::new(*pattern)),
                    escape_char: escape_char.map(|e| escape_string(*e)),
                }),
            },
            E::SimilarTo {
                negated,
                expr,
                pattern,
                escape_char,
            } => Self {
                r#type: kind::similar_to(),
                value: ExprEnum::SimilarTo(SimilarTo {
                    expr: Box::new(Self::new(*expr)),
                    negated,
                    pattern: Box::new(Self::new(*pattern)),
                    escape_char: escape_char.map(|e| escape_string(*e)),
                }),
            },
            E::UnaryOp { op, expr } => Self {
                r#type: kind::unary_op(),
                value: ExprEnum::UnaryOp(UnaryOp {
                    op: op.into(),
                    expr: Box::new(Self::new(*expr)),
                }),
            },
            E::Value(value) => Self {
                r#type: kind::value(),
                value: ExprEnum::Value(value.value.into()),
            },
            _ => Self::unsupported(),
        }
    }
}

fn escape_string(expr: ast::Expr) -> String {
    match expr {
        ast::Expr::Value(ast::ValueWithSpan {
            value: ast::Value::SingleQuotedString(s),
            ..
        }) => s,
        other => other.to_string(),
    }
}

#[derive(NifStruct)]
#[module = "SqlParser.Select"]
#[derive(Clone)]
pub struct Select {
    pub distinct: bool,
    // pub top: Option<Top>,
    pub projection: Vec<SelectItem>,
    // pub into: Option<SelectInto>,
    pub from: Vec<TableWithJoins>,
    // pub lateral_views: Vec<LateralView>,
    pub selection: Option<Expr>,
    pub group_by: Vec<Expr>,
    // pub cluster_by: Vec<Expr>,
    // pub distribute_by: Vec<Expr>,
    pub sort_by: Vec<Expr>,
    pub having: Option<Expr>,
    // pub qualify: Option<Expr>,
}
impl Select {
    fn new(select: ast::Select) -> Self {
        Self {
            distinct: matches!(
                select.distinct,
                Some(ast::Distinct::Distinct | ast::Distinct::On(_))
            ),
            projection: select
                .projection
                .into_iter()
                .map(|item| match item {
                    ast::SelectItem::Wildcard(_) => SelectItem::Wildcard(Wildcard::new()),
                    ast::SelectItem::UnnamedExpr(expr) => SelectItem::UnnamedExpr(Expr::new(expr)),
                    ast::SelectItem::ExprWithAlias { expr, alias } => {
                        SelectItem::ExprWithAlias(ExprWithAlias {
                            expr: Expr::new(expr),
                            alias: alias.into(),
                        })
                    }
                    _ => SelectItem::NotImplemented(result_atoms::not_implemented()),
                })
                .collect(),
            from: select.from.into_iter().map(TableWithJoins::new).collect(),
            selection: select.selection.map(Expr::new),
            group_by: match select.group_by {
                ast::GroupByExpr::Expressions(exprs, _) => {
                    exprs.into_iter().map(Expr::new).collect()
                }
                ast::GroupByExpr::All(_) => vec![Expr::unsupported()],
            },
            sort_by: select
                .sort_by
                .into_iter()
                .map(|sort| Expr::new(sort.expr))
                .collect(),
            having: select.having.map(Expr::new),
        }
    }
}

#[derive(Clone, NifStruct)]
#[module = "SqlParser.Offset"]
pub struct Offset {
    pub value: Expr,
    pub rows: OffsetRows,
}

#[derive(NifStruct)]
//#[rustler(encode)]
#[derive(Clone)]
#[module = "SqlParser.OrderByExpr"]
pub struct OrderByExpr {
    pub expr: Expr,
    pub asc: Option<bool>,
    pub nulls_first: Option<bool>,
}

#[derive(Clone, NifStruct)]
// #[rustler(encode)]
#[module = "SqlParser.Query"]
pub struct Query {
    // pub with: Option<With>,
    pub body: SetExpr,
    pub order_by: Vec<OrderByExpr>,
    pub limit: Option<Expr>,
    pub offset: Option<Offset>,
    // pub fetch: Option<Fetch>,
    // pub lock: Option<LockType>,
}
#[derive(NifTaggedEnum, Clone)]
pub enum OffsetRows {
    None,
    Row,
    Rows,
}

impl From<ast::SetExpr> for SetExpr {
    fn from(set_expr: ast::SetExpr) -> Self {
        match set_expr {
            ast::SetExpr::Select(select) => Self::Select(Select::new(*select)),
            ast::SetExpr::Query(query) => Self::Query(Box::new(Query::new(*query))),
            ast::SetExpr::Values(values) => Self::Values(Values {
                rows: values
                    .rows
                    .into_iter()
                    .map(|row| row.content.into_iter().map(Expr::new).collect())
                    .collect(),
                explicit_row: values.explicit_row,
            }),
            ast::SetExpr::SetOperation {
                op,
                set_quantifier,
                left,
                right,
            } => Self::SetOperation(SetOperation {
                op: match op {
                    ast::SetOperator::Union => SetOperator::Union,
                    ast::SetOperator::Except => SetOperator::Except,
                    ast::SetOperator::Intersect => SetOperator::Intersect,
                    ast::SetOperator::Minus => SetOperator::Minus,
                },
                set_quantifier: match set_quantifier {
                    ast::SetQuantifier::All => SetQuantifier::All,
                    ast::SetQuantifier::Distinct => SetQuantifier::Distinct,
                    ast::SetQuantifier::ByName => SetQuantifier::ByName,
                    ast::SetQuantifier::AllByName => SetQuantifier::AllByName,
                    ast::SetQuantifier::DistinctByName => SetQuantifier::DistinctByName,
                    ast::SetQuantifier::None => SetQuantifier::None,
                },
                left: Box::new((*left).into()),
                right: Box::new((*right).into()),
            }),
            _ => Self::NotImplemented(result_atoms::not_implemented()),
        }
    }
}

impl Query {
    fn new(query: ast::Query) -> Self {
        let (limit, offset) = match query.limit_clause {
            Some(ast::LimitClause::LimitOffset { limit, offset, .. }) => (limit, offset),
            Some(ast::LimitClause::OffsetCommaLimit { offset, limit }) => (
                Some(limit),
                Some(ast::Offset {
                    value: offset,
                    rows: ast::OffsetRows::None,
                }),
            ),
            None => (None, None),
        };
        Self {
            body: (*query.body).into(),
            order_by: match query.order_by.map(|order| order.kind) {
                Some(ast::OrderByKind::Expressions(exprs)) => exprs
                    .into_iter()
                    .map(|order| OrderByExpr::new(Expr::new(order.expr), order.options))
                    .collect(),
                Some(ast::OrderByKind::All(options)) => {
                    vec![OrderByExpr::new(Expr::unsupported(), options)]
                }
                None => Vec::new(),
            },
            limit: limit.map(Expr::new),
            offset: offset.map(|offset| Offset {
                value: Expr::new(offset.value),
                rows: match offset.rows {
                    ast::OffsetRows::None => OffsetRows::None,
                    ast::OffsetRows::Row => OffsetRows::Row,
                    ast::OffsetRows::Rows => OffsetRows::Rows,
                },
            }),
        }
    }
}

impl OrderByExpr {
    fn new(expr: Expr, options: ast::OrderByOptions) -> Self {
        Self {
            expr,
            asc: match options.sort {
                Some(ast::OrderBySort::Asc) => Some(true),
                Some(ast::OrderBySort::Desc) => Some(false),
                _ => None,
            },
            nulls_first: options.nulls_first,
        }
    }
}

#[derive(Clone, NifUntaggedEnum)]
pub enum Statement {
    Query(Query),
    NotImplemented(Atom),
}
