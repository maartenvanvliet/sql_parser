defmodule SqlParserTest do
  use ExUnit.Case
  doctest SqlParser

  test "preserves join constraints, ordering and pagination when converting back to SQL" do
    sql =
      "SELECT DISTINCT a.id AS key_id FROM app.a JOIN b ON a.id = b.a_id " <>
        "WHERE b.x IS NOT NULL GROUP BY a.id ORDER BY a.id DESC NULLS LAST LIMIT 5 OFFSET 2 ROWS"

    assert {:ok, [query]} = SqlParser.parse(sql, :postgres)
    assert [%SqlParser.OrderByExpr{asc: false, nulls_first: false}] = query.order_by

    assert %SqlParser.Offset{rows: :rows, value: %{value: %SqlParser.Number{value: "2"}}} =
             query.offset

    assert {:ok, ^sql} = SqlParser.to_sql(%SqlParser.Document{statements: [query]})
  end

  test "MySQL LIMIT offset, count keeps the two operands in the correct order" do
    assert {:ok, [query]} = SqlParser.parse("SELECT * FROM t LIMIT 2, 5", :mysql)
    assert %SqlParser.Expr{value: %SqlParser.Number{value: "5"}} = query.limit

    assert %SqlParser.Offset{rows: :none, value: %{value: %SqlParser.Number{value: "2"}}} =
             query.offset
  end

  test "quantifiers remain on the right side of comparisons" do
    for {sql, kind} <- [{"x = ANY(y)", :any_op}, {"x > ALL(y)", :all_op}] do
      assert {:ok, [query]} = SqlParser.parse("SELECT * FROM t WHERE " <> sql, :postgres)

      assert %SqlParser.BinaryOp{
               left: %{value: %SqlParser.Ident{value: "x"}},
               right: %SqlParser.Expr{type: ^kind, value: %{value: %SqlParser.Ident{value: "y"}}}
             } = query.body.selection.value
    end
  end

  test "round-trips predicates, joins and value rows" do
    for sql <- [
          "SELECT * FROM a LEFT JOIN b USING (id) WHERE id IN (1, 2)",
          "SELECT * FROM a CROSS JOIN b WHERE a.id IN (SELECT id FROM c)",
          "SELECT x FROM t WHERE x BETWEEN 1 AND 3 AND y LIKE 'a!%' ESCAPE '!'",
          "VALUES (1, NULL), (2, 'two') UNION ALL SELECT 3, 'three'"
        ] do
      assert {:ok, statements} = SqlParser.parse(sql)
      assert {:ok, rendered} = SqlParser.to_sql(%SqlParser.Document{statements: statements})
      assert {:ok, ^statements} = SqlParser.parse(rendered)
    end
  end

  test "unsupported expressions cannot silently become different SQL" do
    assert {:ok, statements} = SqlParser.parse("SELECT COUNT(*) FROM t")

    assert {:error, :not_implemented} =
             SqlParser.to_sql(%SqlParser.Document{statements: statements})
  end

  test "recursion limit" do
    assert {:error, "sql parser error: recursion limit exceeded"} =
             SqlParser.parse("SELECT * FROM a WHERE b.a = c", recursion_limit: 1)
  end

  test "simple query" do
    assert {:ok, [query]} = SqlParser.parse("SELECT * FROM a WHERE b.a = c")

    assert %SqlParser.Query{
             body: %SqlParser.Select{
               projection: [%SqlParser.Wildcard{}],
               selection: _,
               from: [
                 %SqlParser.TableWithJoins{
                   relation: %SqlParser.Table{
                     name: %SqlParser.ObjectName{
                       names: [%SqlParser.Ident{quote_style: nil, value: "a"}]
                     }
                   }
                 }
               ]
             }
           } = query
  end

  test "update query" do
    assert {:ok, [:not_implemented]} ==
             SqlParser.parse("UPDATE foo SET bar = 1")
  end

  test "group query" do
    assert {:ok, [_query]} = SqlParser.parse("SELECT * FROM a group by e")
  end

  test "order by query" do
    assert {:ok,
            [
              %SqlParser.Query{
                body: %SqlParser.Select{
                  distinct: false,
                  from: [
                    %SqlParser.TableWithJoins{
                      joins: [],
                      relation: %SqlParser.Table{
                        name: %SqlParser.ObjectName{
                          names: [%SqlParser.Ident{quote_style: nil, value: "a"}]
                        }
                      }
                    }
                  ],
                  group_by: [],
                  having: nil,
                  projection: [%SqlParser.Wildcard{}],
                  selection: nil,
                  sort_by: []
                },
                order_by: [
                  %SqlParser.OrderByExpr{
                    expr: %SqlParser.Expr{
                      type: :identifier,
                      value: %SqlParser.Ident{quote_style: nil, value: "f"}
                    },
                    asc: nil,
                    nulls_first: nil
                  }
                ],
                limit: nil,
                offset: nil
              }
            ]} ==
             SqlParser.parse("SELECT * FROM a ORDER BY f")
  end

  @ops %{
    plus: "+",
    minus: "-",
    multiply: "*",
    divide: "/",
    modulo: "%",
    string_concat: "||",
    gt: ">",
    lt: "<",
    gt_eq: ">=",
    lt_eq: "<=",
    spaceship: "<=>",
    eq: "=",
    not_eq: "<>",
    and: "AND",
    or: "OR",
    xor: "XOR",
    bitwise_or: "|",
    bitwise_and: "&",
    bitwise_xor: "^"
    # pg_bitwise_xor: "#",
    # pg_bitwise_shift_left: "<<",
    # pg_bitwise_shift_right: ">>",
    # pg_regex_match: "~",
    # pg_regex_imatch: "~*",
    # pg_regex_not_match: "!~",
    # pg_regex_not_imatch: "!~*"
  }

  test "ops work" do
    for {name, op} <- @ops do
      assert {:ok, [%SqlParser.Query{} = doc]} =
               SqlParser.parse("SELECT * FROM a WHERE b.a #{op} d")

      assert %SqlParser.Query{
               body: %SqlParser.Select{
                 selection: %SqlParser.Expr{
                   type: :binary_op,
                   value: %SqlParser.BinaryOp{
                     left: _,
                     op: ^name,
                     right: _
                   }
                 }
               }
             } = doc
    end
  end

  test "join work" do
    assert {:ok, [%SqlParser.Query{} = doc]} =
             SqlParser.parse("SELECT * FROM a JOIN b on a.id = b.a_id WHERE b.a = d")

    assert %SqlParser.Query{
             body: %SqlParser.Select{
               from: [
                 %SqlParser.TableWithJoins{
                   relation: %SqlParser.Table{
                     name: %SqlParser.ObjectName{
                       names: [%SqlParser.Ident{quote_style: nil, value: "a"}]
                     }
                   },
                   joins: [
                     %SqlParser.Join{
                       join_operator: %SqlParser.JoinOperator{
                         operator: %{
                           __struct__: SqlParser.JoinConstraint,
                           constraint: %SqlParser.Expr{
                             type: :binary_op,
                             value: %SqlParser.BinaryOp{
                               left: %SqlParser.Expr{
                                 type: :compound_identifier,
                                 value: [
                                   %SqlParser.Ident{quote_style: nil, value: "a"},
                                   %SqlParser.Ident{quote_style: nil, value: "id"}
                                 ]
                               },
                               op: :eq,
                               right: %SqlParser.Expr{
                                 type: :compound_identifier,
                                 value: [
                                   %SqlParser.Ident{quote_style: nil, value: "b"},
                                   %SqlParser.Ident{quote_style: nil, value: "a_id"}
                                 ]
                               }
                             }
                           },
                           kind: :on
                         },
                         kind: :inner
                       },
                       relation: %SqlParser.Table{
                         name: %SqlParser.ObjectName{
                           names: [%SqlParser.Ident{quote_style: nil, value: "b"}]
                         }
                       }
                     }
                   ]
                 }
               ]
             }
           } = doc
  end

  @exprs %{
    %SqlParser.Expr{
      type: :binary_op,
      value: %SqlParser.BinaryOp{
        left: %SqlParser.Expr{
          type: :identifier,
          value: %SqlParser.Ident{quote_style: nil, value: "a"}
        },
        op: :eq,
        right: %SqlParser.Expr{
          type: :value,
          value: %SqlParser.Number{
            long: false,
            value: "18446744073709551616.18446744073709551616"
          }
        }
      }
    } => "a = 18446744073709551616.18446744073709551616",
    %SqlParser.Expr{
      type: :is_null,
      value: %SqlParser.Expr{
        type: :identifier,
        value: %SqlParser.Ident{quote_style: nil, value: "c"}
      }
    } => "c IS NULL"
  }

  test "expr work" do
    for {expected_selection, expr} <- @exprs do
      assert {:ok, [query]} = SqlParser.parse("SELECT c as b from a WHERE #{expr}")

      assert %SqlParser.Query{
               body: %SqlParser.Select{
                 selection: selection
               }
             } = query

      assert expected_selection == selection
    end
  end
end
