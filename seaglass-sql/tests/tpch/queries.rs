/// Supported adapted queries: (TPC-H id, adapted SQL).
///
/// Substitution parameters use the standard TPC-H defaults recorded in
/// tests/tpch/SUPPORT_MATRIX.md.
const SUPPORTED_QUERIES: [(&str, &str); 6] = [
    (
        "q1",
        "select l_returnflag, l_linestatus, \
         sum(l_quantity) as sum_qty, \
         sum(l_extendedprice) as sum_base_price, \
         sum(l_extendedprice * (1 - l_discount)) as sum_disc_price, \
         sum(l_extendedprice * (1 - l_discount) * (1 + l_tax)) as sum_charge, \
         avg(l_quantity) as avg_qty, \
         avg(l_extendedprice) as avg_price, \
         avg(l_discount) as avg_disc, \
         count(*) as count_order \
         from lineitem \
         where l_shipdate <= DATE '1998-09-02' \
         group by l_returnflag, l_linestatus \
         order by l_returnflag, l_linestatus",
    ),
    (
        "q3",
        "select l_orderkey, \
         sum(l_extendedprice * (1 - l_discount)) as revenue, \
         o_orderdate, o_shippriority \
         from customer, orders, lineitem \
         where c_mktsegment = 'BUILDING' \
         and c_custkey = o_custkey \
         and l_orderkey = o_orderkey \
         and o_orderdate < DATE '1995-03-15' \
         and l_shipdate > DATE '1995-03-15' \
         group by l_orderkey, o_orderdate, o_shippriority \
         order by revenue desc, o_orderdate \
         limit 10",
    ),
    (
        "q6",
        "select sum(l_extendedprice * l_discount) as revenue \
         from lineitem \
         where l_shipdate >= DATE '1994-01-01' \
         and l_shipdate < DATE '1995-01-01' \
         and l_discount between 0.05 and 0.07 \
         and l_quantity < 24",
    ),
    (
        "q10",
        "select c_custkey, c_name, \
         sum(l_extendedprice * (1 - l_discount)) as revenue, \
         c_acctbal, n_name, c_address, c_phone, c_comment \
         from customer, orders, lineitem, nation \
         where c_custkey = o_custkey \
         and l_orderkey = o_orderkey \
         and o_orderdate >= DATE '1993-10-01' \
         and o_orderdate < DATE '1994-01-01' \
         and l_returnflag = 'R' \
         and c_nationkey = n_nationkey \
         group by c_custkey, c_name, c_acctbal, c_phone, n_name, c_address, c_comment \
         order by revenue desc \
         limit 20",
    ),
    (
        "q12",
        "select l_shipmode, \
         sum(case when o_orderpriority = '1-URGENT' or o_orderpriority = '2-HIGH' \
             then 1 else 0 end) as high_line_count, \
         sum(case when o_orderpriority <> '1-URGENT' and o_orderpriority <> '2-HIGH' \
             then 1 else 0 end) as low_line_count \
         from orders, lineitem \
         where o_orderkey = l_orderkey \
         and l_shipmode in ('MAIL', 'SHIP') \
         and l_commitdate < l_receiptdate \
         and l_shipdate < l_commitdate \
         and l_receiptdate >= DATE '1994-01-01' \
         and l_receiptdate < DATE '1995-01-01' \
         group by l_shipmode \
         order by l_shipmode",
    ),
    (
        "q14",
        "select 100.00 * \
         sum(case when p_type like 'PROMO%' \
             then l_extendedprice * (1 - l_discount) else 0 end) / \
         sum(l_extendedprice * (1 - l_discount)) as promo_revenue \
         from lineitem, part \
         where l_partkey = p_partkey \
         and l_shipdate >= DATE '1995-09-01' \
         and l_shipdate < DATE '1995-10-01'",
    ),
];

/// Queries the dialect cannot express unchanged yet: (id, reason).
const DEFERRED_QUERIES: [(&str, &str); 16] = [
    ("q2", "correlated subquery in select and order by"),
    ("q4", "EXISTS predicate"),
    (
        "q5",
        "outer-join-free six-table plan unverified against answers",
    ),
    (
        "q7",
        "scalar substr projection with two-sided expression join",
    ),
    ("q8", "nested case aggregation over national share ratio"),
    ("q9", "expression-heavy nation/product profit aggregation"),
    ("q11", "HAVING compared against a subquery result"),
    ("q13", "left outer join with pattern-match counting"),
    ("q15", "CTE feeding a max-enriched aggregate"),
    ("q16", "NOT IN subquery with multi-key grouping"),
    ("q17", "aggregate subquery inside WHERE"),
    ("q18", "IN subquery with GROUP BY/HAVING threshold"),
    ("q19", "multi-branch OR discount ladder"),
    ("q20", "nested IN subquery over supplier availability"),
    ("q21", "EXISTS and NOT EXISTS over lineitem groups"),
    ("q22", "substring derivation with NOT IN and global average"),
];
