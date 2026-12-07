use pseudolearn_api::ApiSession;
use serde_json::{Value, json};

fn execution() -> Result<(ApiSession, Value), String> {
    let mut session = ApiSession::default();
    let analysis = session.call(
        "create_analysis",
        &json!({"program":
        "Algoritmo P\nDimension a[2] Como Entero;\na[0] <- 5;\na[1] <- 7;\nFinAlgoritmo\n"}),
    );
    let analysis = analysis
        .pointer("/value/resource")
        .ok_or("missing analysis")?;
    let started = session.call("start", &json!({"analysis":analysis}));
    let resource = started
        .pointer("/value/resource")
        .ok_or("missing execution")?
        .clone();
    Ok((session, resource))
}

#[test]
fn partial_queries_preserve_historical_values_and_validate_ranges() -> Result<(), String> {
    let (mut session, resource) = execution()?;
    let finished = session.call("advance", &json!({"resource":resource,"batch_size":4096}));
    assert_eq!(
        finished.pointer("/value/termination/kind"),
        Some(&json!("completed"))
    );
    let query = json!({"resource":resource,"event":3,"reference":1,"start":0,"length":2});
    assert_eq!(
        session.call("query_array_slice", &query),
        json!({"value":[{"valor":"5"},{"sin_valor":true}]})
    );
    let variables = session.call(
        "query_variables",
        &json!({"resource":resource,"event":3,"frame":0}),
    );
    assert_eq!(variables, json!({"value":{"a":{"ref":1}}}));
    for invalid in [
        json!({"reference":1,"start":2,"length":1}),
        json!({"reference":u64::MAX,"start":0,"length":0}),
        json!({"reference":1,"start":u64::MAX,"length":1}),
    ] {
        let mut arguments = invalid;
        let fields = arguments.as_object_mut().ok_or("invalid query")?;
        fields.insert("resource".to_owned(), resource.clone());
        fields.insert("event".to_owned(), json!(3));
        assert_eq!(
            session
                .call("query_array_slice", &arguments)
                .pointer("/failure/family"),
            Some(&json!("usage"))
        );
    }
    assert_eq!(
        session.call(
            "query_array_slice",
            &json!({"resource":resource,"event":3,"reference":1,"start":2,"length":0})
        ),
        json!({"value":[]})
    );
    Ok(())
}

#[test]
fn trimmed_history_rejects_discarded_events_and_cannot_resurrect_them() -> Result<(), String> {
    let (mut session, resource) = execution()?;
    assert_eq!(
        session.call("set_retention", &json!({"resource":resource,"events":1})),
        json!({"value":null})
    );
    session.call("advance", &json!({"resource":resource,"batch_size":4}));
    let expected = session.call("query_state", &json!({"resource":resource,"event":3}));
    assert!(expected.get("value").is_some(), "{expected}");
    assert_eq!(
        session.call("horizon", &json!({"resource":resource})),
        json!({"value":{"first":3,"last":3}})
    );
    assert_eq!(
        session
            .call("query_state", &json!({"resource":resource,"event":2}))
            .pointer("/failure/family"),
        Some(&json!("usage"))
    );
    session.call("set_retention", &json!({"resource":resource,"events":4096}));
    assert_eq!(
        session.call("query_state", &json!({"resource":resource,"event":3})),
        expected
    );
    let terminal = session.call("advance", &json!({"resource":resource,"batch_size":4096}));
    assert_eq!(
        terminal.pointer("/value/termination/kind"),
        Some(&json!("completed"))
    );
    assert_eq!(
        session
            .call("query_state", &json!({"resource":resource,"event":2}))
            .pointer("/failure/family"),
        Some(&json!("usage"))
    );
    assert_eq!(
        session.call("query_state", &json!({"resource":resource,"event":3})),
        expected
    );
    Ok(())
}

#[test]
fn array_slices_above_the_page_limit_are_usage_errors() -> Result<(), String> {
    let (mut session, resource) = execution()?;
    session.call("advance", &json!({"resource":resource,"batch_size":4096}));
    for length in [4097_u64, u64::MAX] {
        let response = session.call(
            "query_array_slice",
            &json!({"resource":resource,"event":3,"reference":1,"start":0,"length":length}),
        );
        assert_eq!(response.pointer("/failure/family"), Some(&json!("usage")));
    }
    Ok(())
}

const ABANDONED_ARRAYS: &str = "Algoritmo P\nPara i <- 1 Hasta 3 Con Paso 1 Hacer\nDimension a[2] Como Entero;\na[0] <- i;\nFinPara\nEscribir 1;\nFinAlgoritmo\n";

fn finished(program: &str) -> Result<(ApiSession, Value), String> {
    let mut session = ApiSession::default();
    let analysis = session
        .call("create_analysis", &json!({"program":program}))
        .pointer("/value/resource")
        .cloned()
        .ok_or("missing analysis")?;
    let resource = session
        .call("start", &json!({"analysis":analysis}))
        .pointer("/value/resource")
        .cloned()
        .ok_or("missing execution")?;
    session.call("advance", &json!({"resource":resource,"batch_size":4096}));
    Ok((session, resource))
}

fn family(response: &Value) -> Option<&Value> {
    response.pointer("/failure/family")
}

#[test]
fn identity_queries_resolve_only_objects_published_at_that_event() -> Result<(), String> {
    let (mut session, resource) = finished(ABANDONED_ARRAYS)?;
    let published = session.call(
        "query_object",
        &json!({"resource":resource,"event":10,"reference":2}),
    );
    assert_eq!(
        published,
        json!({"value":{"arreglo":{"dimensiones":[2],"celdas":[{"valor":"2"},{"sin_valor":true}]}}})
    );
    for (operation, arguments) in [
        ("query_object", json!({"reference":1})),
        (
            "query_array_slice",
            json!({"reference":1,"start":0,"length":1}),
        ),
        ("query_object", json!({"reference":u64::MAX})),
    ] {
        let mut arguments = arguments;
        let fields = arguments.as_object_mut().ok_or("invalid query")?;
        fields.insert("resource".to_owned(), resource.clone());
        fields.insert("event".to_owned(), json!(10));
        let response = session.call(operation, &arguments);
        assert_eq!(
            family(&response),
            Some(&json!("usage")),
            "{operation}: {response}"
        );
    }
    Ok(())
}

#[test]
fn identity_pages_reject_objects_the_view_no_longer_reaches() -> Result<(), String> {
    let (mut session, resource) = finished(ABANDONED_ARRAYS)?;
    for query in ["array_cells", "object_fields"] {
        let page = |target: u64| json!({"resource":resource,"event":10,"query":query,"target":target,"page_size":1});
        let rejected = session.call("query_page", &page(1));
        assert_eq!(
            family(&rejected),
            Some(&json!("usage")),
            "{query}: {rejected}"
        );
        let accepted = session.call("query_page", &page(2));
        assert_eq!(
            accepted.pointer("/value/total"),
            Some(&json!(2)),
            "{query}: {accepted}"
        );
    }
    let after_loop = session.call(
        "query_page",
        &json!({"resource":resource,"event":18,"query":"array_cells","target":3,"page_size":1}),
    );
    assert_eq!(family(&after_loop), Some(&json!("usage")), "{after_loop}");
    Ok(())
}
