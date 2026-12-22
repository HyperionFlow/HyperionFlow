#[cfg(test)]
mod expression_folder {
    use hyperion_lang::{pipeline::PipelineAST, scan_mode::ScanMode};
    use hyperion_sql::{
        compiler::{SQLQueryCompiler, SystemFieldResolver},
        stores::postgres::database::PostgreSQL,
    };
    use rstest::rstest;

    fn window_compiler() -> SQLQueryCompiler {
        SQLQueryCompiler::new(
            SystemFieldResolver::new(
                "_key".to_string(),
                "_ingestion_time".to_string(),
                "_processing_time".to_string(),
            ),
            ScanMode::Windowed,
        )
    }

    fn incremental_compiler() -> SQLQueryCompiler {
        SQLQueryCompiler::new(
            SystemFieldResolver::new(
                "_key".to_string(),
                "_ingestion_time".to_string(),
                "_processing_time".to_string(),
            ),
            ScanMode::Incremental {
                cursor_field: "_processing_time".to_string(),
            },
        )
    }

    #[rstest]
    #[case("ABS")]
    #[case("AVG")]
    #[case("CEILING")]
    #[case("COUNT")]
    #[case("EXP")]
    #[case("FLOOR")]
    #[case("MAX")]
    #[case("MIN")]
    #[case("SIGN")]
    #[case("SQRT")]
    #[case("SQUARE")]
    #[case("SUM")]
    fn query_unary_function(#[case] f: &str) {
        let query = format!("FROM SQL(users) |> PROJECT {f}(age) AS age INTO SQL(people)");
        let ast = PipelineAST::parse(query.as_str());
        if let Err(e) = ast {
            panic!("{}", e)
        }
        let plan = ast.unwrap().plan();

        let query = plan.fold(&mut incremental_compiler());
        if let Err(e) = query {
            panic!("{}", e)
        }
        let query = query.unwrap();

        let s = query.build(&PostgreSQL);

        if let Err(e) = s {
            panic!("{e}")
        }

        let s = s.unwrap();

        assert_eq!(
            s,
            format!(
                "INSERT INTO people (age) SELECT {f}(age) AS age FROM users WHERE _processing_time >= $1 AND _processing_time <= $2"
            )
        )
    }

    #[rstest]
    #[case("age", "INSERT INTO people (age) SELECT age FROM users")]
    #[case(
        "age, value",
        "INSERT INTO people (age, value) SELECT age, value FROM users"
    )]
    #[case(
        "EXP(age) AS exp_age, value",
        "INSERT INTO people (exp_age, value) SELECT EXP(age) AS exp_age, value FROM users"
    )]
    #[case(
        "age, EXP(value) AS exp_value",
        "INSERT INTO people (age, exp_value) SELECT age, EXP(value) AS exp_value FROM users"
    )]
    #[case(
        "EXP(age) AS exp_age, EXP(value) AS exp_value",
        "INSERT INTO people (exp_age, exp_value) SELECT EXP(age) AS exp_age, EXP(value) AS exp_value FROM users"
    )]
    fn query_projection(#[case] project: &str, #[case] expected: &str) {
        let query = format!("FROM SQL(users) |> PROJECT {project} INTO SQL(people)");
        let ast = PipelineAST::parse(query.as_str());
        if let Err(e) = ast {
            panic!("{}", e)
        }
        let plan = ast.unwrap().plan();

        let query = plan.fold(&mut incremental_compiler());
        if let Err(e) = query {
            panic!("{e}")
        }
        let query = query.unwrap();

        let s = query.build(&PostgreSQL);

        if let Err(e) = s {
            panic!("{e}")
        }

        let s = s.unwrap();

        assert_eq!(
            s,
            format!(
                "{expected} WHERE _processing_time >= $1 AND _processing_time <= $2"
            )
        )
    }

    #[rstest]
    #[case("EXP(age)")]
    #[case("EXP(EXP(age))")]
    fn query_filter(#[case] filter: &str) {
        let query = format!("FROM SQL(users) |> PROJECT age |> FILTER {filter} INTO SQL(people)");
        let ast = PipelineAST::parse(query.as_str());
        if let Err(e) = ast {
            panic!("{}", e)
        }
        let plan = ast.unwrap().plan();

        let query = plan.fold(&mut incremental_compiler());
        if let Err(e) = query {
            panic!("{}", e)
        }
        let query = query.unwrap();

        let s = query.build(&PostgreSQL);

        if let Err(e) = s {
            panic!("{e}")
        }

        let s = s.unwrap();

        assert_eq!(
            s,
            format!(
                "INSERT INTO people (age) SELECT age FROM users WHERE _processing_time >= $1 AND _processing_time <= $2 AND {filter}"
            )
        );
    }

    #[test]
    fn query_tumble_window() {
        let query = format!(
            "FROM SQL(users)
            |> PROJECT age
            |> FILTER EXP(age)
            |> WINDOW TUMBLE(col=_processing_time, size=10 SECONDS)
            INTO SQL(people)"
        );

        let ast = PipelineAST::parse(&query);
        if let Err(e) = ast {
            panic!("{}", e)
        }

        let plan = ast.unwrap().plan();

        let query = plan.fold(&mut window_compiler());
        if let Err(e) = query {
            panic!("{}", e)
        }

        let query = query.unwrap();

        let s = query.build(&PostgreSQL);

        if let Err(e) = s {
            panic!("{e}")
        }

        let s = s.unwrap();

        assert_eq!(
            s,
            format!(
                "INSERT INTO people (age) SELECT age FROM users WHERE (EXP(age)) AND (_processing_time >= $1 AND _processing_time <= $2)"
            )
        )
    }

    #[test]
    fn query_aggregate() {
        let query = format!(
            "FROM SQL(users)
            |> FILTER SQL(age > 25)
            |> WINDOW TUMBLE(col=_processing_time, size=10 SECONDS)
            |> AGGREGATE AVG(age) AS avg BY lastname
            |> PROJECT avg
            INTO SQL(people)"
        );

        let ast = PipelineAST::parse(&query);
        if let Err(e) = ast {
            panic!("{}", e)
        }

        let plan = ast.unwrap().plan();
        dbg!(&plan);

        let query = plan.fold(&mut window_compiler());
        if let Err(e) = query {
            panic!("{}", e)
        }

        let query = query.unwrap();

        let s = query.build(&PostgreSQL);

        if let Err(e) = s {
            panic!("{e}")
        }

        let s = s.unwrap();

        assert_eq!(
            s,
            format!(
                "INSERT INTO people (avg) SELECT AVG(age) AS avg FROM users WHERE (age > 25) AND (_processing_time >= $1 AND _processing_time <= $2) GROUP BY lastname"
            )
        )
    }

    #[test]
    fn query_raw_sql_expression() {
        let query = "FROM SQL(users) |> PROJECT SQL(age + 1) AS next_age INTO SQL(people)";
        let ast = PipelineAST::parse(query).expect("query should parse");
        let query = ast
            .plan()
            .fold(&mut incremental_compiler())
            .expect("query should compile");

        assert_eq!(
            query.build(&PostgreSQL).expect("query should build"),
            "INSERT INTO people (next_age) SELECT age + 1 AS next_age FROM users WHERE _processing_time >= $1 AND _processing_time <= $2"
        );
    }

    #[test]
    fn query_aggregate_by_system_key() {
        let query = "FROM SQL(users)
            |> AGGREGATE AVG(age) AS average_age BY __KEY__
            INTO SQL(people)";
        let ast = PipelineAST::parse(query).expect("query should parse");
        let query = ast
            .plan()
            .fold(&mut incremental_compiler())
            .expect("query should compile");

        assert_eq!(
            query.build(&PostgreSQL).expect("query should build"),
            "INSERT INTO people (average_age, _key) SELECT AVG(age) AS average_age, _key FROM users WHERE _processing_time >= $1 AND _processing_time <= $2 GROUP BY _key"
        );
    }

    #[test]
    fn query_aggregate_by_multiple_fields() {
        let query = "FROM SQL(users)
            |> AGGREGATE SUM(value) AS total BY lastname, firstname
            INTO SQL(people)";
        let ast = PipelineAST::parse(query).expect("query should parse");
        let query = ast
            .plan()
            .fold(&mut incremental_compiler())
            .expect("query should compile");

        assert_eq!(
            query.build(&PostgreSQL).expect("query should build"),
            "INSERT INTO people (total) SELECT SUM(value) AS total FROM users WHERE _processing_time >= $1 AND _processing_time <= $2 GROUP BY lastname, firstname"
        );
    }
}
