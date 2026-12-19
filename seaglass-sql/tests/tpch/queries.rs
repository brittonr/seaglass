/// Supported queries: (TPC-H id, SQL). q1, q2, q4, q5, q7, q8, q9, q11, q13,
/// q16, q17, q18, q19, q20, q21, and q22 are the standard texts; the rest are adapted.
///
/// Substitution parameters use the standard TPC-H defaults recorded in
/// tests/tpch/SUPPORT_MATRIX.md.
const SUPPORTED_QUERIES: [(&str, &str); 22] = [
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
         where l_shipdate <= DATE '1998-12-01' - interval '90' day \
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
         and l_shipdate < DATE '1994-01-01' + interval '1' year \
         and l_discount between 0.06 - 0.01 and 0.06 + 0.01 \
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
         and o_orderdate < DATE '1993-10-01' + interval '3' month \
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
         and l_receiptdate < DATE '1994-01-01' + interval '1' year \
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
         and l_shipdate < DATE '1995-09-01' + interval '1' month",
    ),
    (
        "q2",
        r#"select s_acctbal, s_name, n_name, p_partkey, p_mfgr, s_address, s_phone, s_comment
           from part, supplier, partsupp, nation, region
           where p_partkey = ps_partkey
             and s_suppkey = ps_suppkey
             and p_size = 15
             and p_type like '%BRASS'
             and s_nationkey = n_nationkey
             and n_regionkey = r_regionkey
             and r_name = 'EUROPE'
             and ps_supplycost = (
                 select min(ps_supplycost)
                 from partsupp, supplier, nation, region
                 where p_partkey = ps_partkey
                   and s_suppkey = ps_suppkey
                   and s_nationkey = n_nationkey
                   and n_regionkey = r_regionkey
                   and r_name = 'EUROPE')
           order by s_acctbal desc, n_name, s_name, p_partkey
           limit 100"#,
    ),
    (
        "q4",
        r#"select o_orderpriority, count(*) as order_count
        from orders
        where o_orderdate >= date '1993-07-01'
          and o_orderdate < date '1993-07-01' + interval '3' month
          and exists (
              select * from lineitem
              where l_orderkey = o_orderkey and l_commitdate < l_receiptdate)
        group by o_orderpriority
        order by o_orderpriority"#,
    ),
    (
        "q5",
        r#"select n_name, sum(l_extendedprice * (1 - l_discount)) as revenue from customer, orders, lineitem, supplier, nation, region where c_custkey = o_custkey and l_orderkey = o_orderkey and l_suppkey = s_suppkey and c_nationkey = s_nationkey and s_nationkey = n_nationkey and n_regionkey = r_regionkey and r_name = 'ASIA' and o_orderdate >= date '1994-01-01' and o_orderdate < date '1994-01-01' + interval '1' year group by n_name order by revenue desc"#,
    ),
    (
        "q7",
        r#"select supp_nation, cust_nation, l_year, sum(volume) as revenue from (select n1.n_name as supp_nation, n2.n_name as cust_nation, extract(year from l_shipdate) as l_year, l_extendedprice * (1 - l_discount) as volume from supplier, lineitem, orders, customer, nation n1, nation n2 where s_suppkey = l_suppkey and o_orderkey = l_orderkey and c_custkey = o_custkey and s_nationkey = n1.n_nationkey and c_nationkey = n2.n_nationkey and ((n1.n_name = 'FRANCE' and n2.n_name = 'GERMANY') or (n1.n_name = 'GERMANY' and n2.n_name = 'FRANCE')) and l_shipdate between date '1995-01-01' and date '1996-12-31') as shipping group by supp_nation, cust_nation, l_year order by supp_nation, cust_nation, l_year"#,
    ),
    (
        "q8",
        r#"select o_year, sum(case when nation = 'BRAZIL' then volume else 0 end) / sum(volume) as mkt_share from (select extract(year from o_orderdate) as o_year, l_extendedprice * (1 - l_discount) as volume, n2.n_name as nation from part, supplier, lineitem, orders, customer, nation n1, nation n2, region where p_partkey = l_partkey and s_suppkey = l_suppkey and l_orderkey = o_orderkey and o_custkey = c_custkey and c_nationkey = n1.n_nationkey and n1.n_regionkey = r_regionkey and r_name = 'AMERICA' and s_nationkey = n2.n_nationkey and o_orderdate between date '1995-01-01' and date '1996-12-31' and p_type = 'ECONOMY ANODIZED STEEL') as all_nations group by o_year order by o_year"#,
    ),
    (
        "q9",
        r#"select nation, o_year, sum(amount) as sum_profit from (select n_name as nation, extract(year from o_orderdate) as o_year, l_extendedprice * (1 - l_discount) - ps_supplycost * l_quantity as amount from part, supplier, lineitem, partsupp, orders, nation where s_suppkey = l_suppkey and ps_suppkey = l_suppkey and ps_partkey = l_partkey and p_partkey = l_partkey and o_orderkey = l_orderkey and s_nationkey = n_nationkey and p_name like '%green%') as profit group by nation, o_year order by nation, o_year desc"#,
    ),
    (
        "q11",
        r#"select ps_partkey, sum(ps_supplycost * ps_availqty) as value
           from partsupp, supplier, nation
           where ps_suppkey = s_suppkey
             and s_nationkey = n_nationkey
             and n_name = 'GERMANY'
           group by ps_partkey
           having sum(ps_supplycost * ps_availqty) > (
               select sum(ps_supplycost * ps_availqty) * 0.0001
               from partsupp, supplier, nation
               where ps_suppkey = s_suppkey
                 and s_nationkey = n_nationkey
                 and n_name = 'GERMANY')
           order by value desc"#,
    ),
    (
        "q13",
        r#"select c_count, count(*) as custdist
           from (
               select c_custkey, count(o_orderkey) as c_count
               from customer
               left outer join orders
                 on c_custkey = o_custkey and o_comment not like '%special%requests%'
               group by c_custkey
           ) as c_orders
           group by c_count
           order by custdist desc, c_count desc"#,
    ),
    (
        "q15",
        r#"with revenue as (
               select l_suppkey as supplier_no,
                      sum(l_extendedprice * (1 - l_discount)) as total_revenue
               from lineitem
               where l_shipdate >= DATE '1996-01-01'
                 and l_shipdate < DATE '1996-01-01' + interval '3' month
               group by l_suppkey
           ), maximum_revenue as (
               select max(total_revenue) as highest_revenue from revenue
           )
           select s_suppkey, s_name, s_address, s_phone, total_revenue
           from supplier join revenue on s_suppkey = supplier_no
           cross join maximum_revenue
           where total_revenue = highest_revenue
           order by s_suppkey"#,
    ),
    (
        "q16",
        r#"select p_brand, p_type, p_size, count(distinct ps_suppkey) as supplier_cnt
           from partsupp, part
           where p_partkey = ps_partkey
             and p_brand <> 'Brand#45'
             and p_type not like 'MEDIUM POLISHED%'
             and p_size in (49, 14, 23, 45, 19, 3, 36, 9)
             and ps_suppkey not in (
                 select s_suppkey from supplier
                 where s_comment like '%Customer%Complaints%')
           group by p_brand, p_type, p_size
           order by supplier_cnt desc, p_brand, p_type, p_size"#,
    ),
    (
        "q17",
        r#"select sum(l_extendedprice) / 7.0 as avg_yearly
           from lineitem, part
           where p_partkey = l_partkey
             and p_brand = 'Brand#23'
             and p_container = 'MED BOX'
             and l_quantity < (
                 select 0.2 * avg(l_quantity) from lineitem
                 where l_partkey = p_partkey)"#,
    ),
    (
        "q18",
        r#"select c_name, c_custkey, o_orderkey, o_orderdate as o_orderdat, o_totalprice, sum(l_quantity) as col6
           from customer, orders, lineitem
           where o_orderkey in (
                 select l_orderkey from lineitem
                 group by l_orderkey
                 having sum(l_quantity) > 300)
             and c_custkey = o_custkey
             and o_orderkey = l_orderkey
           group by c_name, c_custkey, o_orderkey, o_orderdate, o_totalprice
           order by o_totalprice desc, o_orderdate
           limit 100"#,
    ),
    (
        "q19",
        r#"select sum(l_extendedprice* (1 - l_discount)) as revenue from lineitem, part where (p_partkey = l_partkey and p_brand = 'Brand#12' and p_container in ('SM CASE', 'SM BOX', 'SM PACK', 'SM PKG') and l_quantity >= 1 and l_quantity <= 1 + 10 and p_size between 1 and 5 and l_shipmode in ('AIR', 'AIR REG') and l_shipinstruct = 'DELIVER IN PERSON') or (p_partkey = l_partkey and p_brand = 'Brand#23' and p_container in ('MED BAG', 'MED BOX', 'MED PKG', 'MED PACK') and l_quantity >= 10 and l_quantity <= 10 + 10 and p_size between 1 and 10 and l_shipmode in ('AIR', 'AIR REG') and l_shipinstruct = 'DELIVER IN PERSON') or (p_partkey = l_partkey and p_brand = 'Brand#34' and p_container in ('LG CASE', 'LG BOX', 'LG PACK', 'LG PKG') and l_quantity >= 20 and l_quantity <= 20 + 10 and p_size between 1 and 15 and l_shipmode in ('AIR', 'AIR REG') and l_shipinstruct = 'DELIVER IN PERSON')"#,
    ),
    (
        "q20",
        r#"select s_name, s_address
           from supplier, nation
           where s_suppkey in (
                 select ps_suppkey from partsupp
                 where ps_partkey in (select p_partkey from part where p_name like 'forest%')
                   and ps_availqty > (
                       select 0.5 * sum(l_quantity) from lineitem
                       where l_partkey = ps_partkey
                         and l_suppkey = ps_suppkey
                         and l_shipdate >= date '1994-01-01'
                         and l_shipdate < date '1994-01-01' + interval '1' year))
             and s_nationkey = n_nationkey
             and n_name = 'CANADA'
           order by s_name"#,
    ),
    (
        "q21",
        r#"select s_name, count(*) as numwait
           from supplier, lineitem l1, orders, nation
           where s_suppkey = l1.l_suppkey
             and o_orderkey = l1.l_orderkey
             and o_orderstatus = 'F'
             and l1.l_receiptdate > l1.l_commitdate
             and exists (
                 select * from lineitem l2
                 where l2.l_orderkey = l1.l_orderkey and l2.l_suppkey <> l1.l_suppkey)
             and not exists (
                 select * from lineitem l3
                 where l3.l_orderkey = l1.l_orderkey
                   and l3.l_suppkey <> l1.l_suppkey
                   and l3.l_receiptdate > l3.l_commitdate)
             and s_nationkey = n_nationkey
             and n_name = 'SAUDI ARABIA'
           group by s_name
           order by numwait desc, s_name
           limit 100"#,
    ),
    (
        "q22",
        r#"select cntrycode, count(*) as numcust, sum(c_acctbal) as totacctbal
           from (
               select substring(c_phone from 1 for 2) as cntrycode, c_acctbal
               from customer
               where substring(c_phone from 1 for 2) in ('13', '31', '23', '29', '30', '18', '17')
                 and c_acctbal > (
                     select avg(c_acctbal) from customer
                     where c_acctbal > 0.00
                       and substring(c_phone from 1 for 2) in ('13', '31', '23', '29', '30', '18', '17'))
                 and not exists (select * from orders where o_custkey = c_custkey)
           ) as custsale
           group by cntrycode
           order by cntrycode"#,
    ),
];

/// The TPC standard's q17 qualification sample is separate from the pinned HF
/// answer artifact: HF's 348406.02 conflicts with the standard's 348406.05.
const Q17_REFERENCE_RELPATH: &str = "docs/fixtures/tpch-scale1/q17-tpc-validation.json";
const Q17_REFERENCE_DIR: &str = "docs/fixtures/tpch-scale1";
const Q17_TPC_PDF_SHA256: &str =
    "4671013fab77e71b708c3048594e538957bc9d597299d91828b107d5fc43b581";
const Q17_HF_ANSWER_DIGEST: &str =
    "b771386f2b3214b1642d7671df2070dd1666067f2177f1eab3260d47a640c7de";

fn answer_path_for_query(
    repo_root: &std::path::Path,
    fixture_dir: &std::path::Path,
    query_id: &str,
) -> Result<std::path::PathBuf, String> {
    if query_id != "q17" {
        return Ok(fixture_dir.join(ANSWERS_DIR_NAME).join(format!("{query_id}.out")));
    }
    let manifest_bytes = std::fs::read(repo_root.join(Q17_REFERENCE_RELPATH))
        .map_err(|error| format!("read q17 TPC reference manifest: {error}"))?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| format!("parse q17 TPC reference manifest: {error}"))?;
    for (field, expected) in [
        ("/schema", "seaglass.tpch-q17-validation-reference.v1"),
        (
            "/document/url",
            "https://www.tpc.org/tpc_documents_current_versions/pdf/tpc-h_v2.17.2.pdf",
        ),
        ("/document/sha256", Q17_TPC_PDF_SHA256),
        ("/parameters/brand", "Brand#23"),
        ("/parameters/container", "MED BOX"),
        ("/pinned_data/upstream_answer_digest", Q17_HF_ANSWER_DIGEST),
        (
            "/pinned_data/revision",
            "9c4692152388c198138a865af044a1b3e86e07db",
        ),
        ("/pinned_data/upstream_answer", "answers/q17.out"),
        ("/fixture/algorithm", "blake3-256"),
        ("/fixture/canonicalization", "raw-bytes"),
    ] {
        if manifest.pointer(field).and_then(serde_json::Value::as_str) != Some(expected) {
            return Err(format!("q17 TPC reference manifest {field} != {expected}"));
        }
    }
    let fixture_name = manifest
        .pointer("/fixture/path")
        .and_then(serde_json::Value::as_str)
        .ok_or("q17 TPC reference manifest has no fixture path")?;
    if fixture_name != "q17-tpc-validation.out" {
        return Err(format!("unexpected q17 TPC fixture path: {fixture_name}"));
    }
    let path = repo_root.join(Q17_REFERENCE_DIR).join(fixture_name);
    let bytes = std::fs::read(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let expected_size = manifest
        .pointer("/fixture/bytes")
        .and_then(serde_json::Value::as_u64)
        .ok_or("q17 TPC reference manifest has no byte size")?;
    let expected_digest = manifest
        .pointer("/fixture/digest")
        .and_then(serde_json::Value::as_str)
        .ok_or("q17 TPC reference manifest has no digest")?;
    if bytes.len() as u64 != expected_size
        || blake3::hash(&bytes).to_hex().as_str() != expected_digest
    {
        return Err(format!("q17 TPC fixture {} does not match manifest", path.display()));
    }
    Ok(path)
}

/// Independently sealed DuckDB oracle on the pinned `Brand#23` / `MED BOX`
/// inputs. The HF q17.out remains unchanged for provenance; the rail compares
/// q17 instead with TPC-H v2.17.2 §2.4.17.4–5 validation output.
const Q17_INDEPENDENT_SQL: &str = r#"with part_quantities as (
    select l_partkey as quantity_partkey,
           avg(l_quantity) as average_quantity
    from lineitem
    group by l_partkey
)
select count(*) as matched_lines,
       sum(l_extendedprice) as extendedprice_sum,
       sum(l_extendedprice) / 7.0 as avg_yearly
from lineitem
join part on p_partkey = l_partkey
join part_quantities on quantity_partkey = p_partkey
where p_brand = 'Brand#23'
  and p_container = 'MED BOX'
  and l_quantity < 0.2 * average_quantity"#;
