#[cfg(test)]
mod pipeline {
    use hyperion_lang::pipeline::PipelineAST;

    #[test]
    fn composit() {
        let s = r#"
            FROM SQL(users)
            |> FILTER SQL(age < 25)
            |> AGGREGATE AVG(age) AS avg_age BY __WINDOW__
            INTO SQL(people)"#;

        let ast = PipelineAST::parse(s);

        if let Err(e) = ast {
            panic!("{}", e);
        }

        let ast = ast.unwrap();
        let plan = ast.plan();
    }
}
