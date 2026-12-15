use sqlparser::parser::Parser;

use rustler::types::atom;
use rustler::{Atom, Error, NifTaggedEnum};

mod datatypes;
pub use datatypes::Document;

#[derive(NifTaggedEnum)]
// #[rustler(encode)]
pub enum Dialect {
    Ansi,
    BigQuery,
    ClickHouse,
    Generic,
    Hive,
    Mssql,
    Mysql,
    Postgres,
    Redshift,
    Sqlite,
    Snowflake,
}

#[derive(NifTaggedEnum)]
// #[rustler(encode)]
pub enum RecursionLimit {
    Infinity,
    Limit(usize),
}

#[rustler::nif]
fn parse_statements(
    sql: &str,
    dialect: Dialect,
    recursion_limit: RecursionLimit,
) -> Result<(Atom, Document), Error> {
    use sqlparser::dialect as sql;
    let sql_dialect: &dyn sql::Dialect = match dialect {
        Dialect::Ansi => &sql::AnsiDialect {},
        Dialect::BigQuery => &sql::BigQueryDialect,
        Dialect::ClickHouse => &sql::ClickHouseDialect {},
        Dialect::Generic => &sql::GenericDialect,
        Dialect::Hive => &sql::HiveDialect {},
        Dialect::Mssql => &sql::MsSqlDialect {},
        Dialect::Mysql => &sql::MySqlDialect {},
        Dialect::Postgres => &sql::PostgreSqlDialect {},
        Dialect::Redshift => &sql::RedshiftSqlDialect {},
        Dialect::Sqlite => &sql::SQLiteDialect {},
        Dialect::Snowflake => &sql::SnowflakeDialect,
    };

    let mut parser = Parser::new(sql_dialect);
    parser = match recursion_limit {
        RecursionLimit::Infinity => parser,
        RecursionLimit::Limit(limit) => parser.with_recursion_limit(limit),
    };

    parser
        .try_with_sql(sql)
        .and_then(|mut parser| parser.parse_statements())
        .map(|ast| (atom::ok(), Document::new(ast)))
        .map_err(|error| Error::Term(Box::new(error.to_string())))
}

#[rustler::nif]
fn to_sql(ast: Document, _dialect: Dialect) -> Result<(Atom, String), Error> {
    Ok((atom::ok(), ast.into_sql()?))
}

rustler::init!("Elixir.SqlParser.Parse");
