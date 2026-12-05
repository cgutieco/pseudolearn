use crate::arguments::Arguments;
use crate::native_artifacts::ArtifactRequest;
use crate::subject_adapters::PreparedAdapter;
use see_conformance::protocol::{Session, SessionLimits, SessionRole};
use see_model::{
    Corpus,
    contract::Vocabulary,
    properties::{Counterexample, PropertyBinding, PropertyExecutor, PropertyRun},
};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

pub(crate) struct NativeOracle {
    session: Session,
    cases: Vec<Value>,
    vocabulary: Vocabulary,
}

impl NativeOracle {
    pub(crate) fn start(
        arguments: &Arguments,
        corpus: &Corpus,
        engine: &PreparedAdapter,
    ) -> Result<Self, String> {
        let vocabulary: Vocabulary = crate::storage::read_json(
            &arguments.root.join("specifications/cases/vocabulary.json"),
        )?;
        let status = crate::rule_status::RuleStatus::load(&arguments.root, "aot")?;
        let cases: Vec<Value> = see_conformance::runtime_fixtures::cases(corpus, &vocabulary)?
            .into_iter()
            .filter(|fixture| status.case_is_measured(corpus, fixture))
            .collect();
        let limits = SessionLimits {
            role: SessionRole::Oracle,
            startup: Duration::from_secs(30),
            request: Duration::from_secs(30),
        };
        let session = Session::start_with_timeouts(&mut engine.command(), limits)?;
        Ok(Self {
            session,
            cases,
            vocabulary,
        })
    }

    pub(crate) fn finish(mut self) -> Result<String, String> {
        self.session.finish()
    }
}

pub(crate) struct NativeContext<'run> {
    pub(crate) arguments: &'run Arguments,
    pub(crate) subject: &'run mut Session,
    pub(crate) oracle: &'run mut NativeOracle,
    pub(crate) compiler: Option<&'run Path>,
}

pub(crate) fn run(
    binding: &PropertyBinding,
    native: &mut NativeContext<'_>,
) -> Result<PropertyRun, String> {
    let first = crate::property_selection::number(native.arguments, "sample")?.unwrap_or(0);
    let requests = requests(
        binding,
        &native.oracle.cases,
        (&native.oracle.vocabulary, first),
    )?;
    let mut report = initial_report(binding)?;
    for (index, request) in requests.iter().enumerate() {
        let sample = sample_number(native.arguments, index)?;
        let located =
            |error: String| format!("{error}; property {}; sample {sample}", binding.reference);
        let expected = native.oracle.session.request(request).map_err(located)?;
        let (expected, actual) =
            observe(binding, native, (request, &expected), sample).map_err(located)?;
        if expected != actual {
            report.verdict = "incumple".to_owned();
            report.counterexample = Some(counterexample(
                binding,
                request,
                sample,
                (expected, actual),
            )?);
            break;
        }
        report.completed = report.completed.saturating_add(1);
    }
    Ok(report)
}

fn observe(
    binding: &PropertyBinding,
    native: &mut NativeContext<'_>,
    exchange: (&Value, &Value),
    sample: usize,
) -> Result<(Value, Value), String> {
    let (request, expected) = exchange;
    if !crate::native_artifacts::supports(binding.executor) {
        let actual = native.subject.request(&native_request(binding, request)?)?;
        return Ok((contract(expected), contract(&actual)));
    }
    let pseudo = native
        .compiler
        .ok_or("SEE-PROPERTY: artifact properties need the pseudo adapter of the subject")?;
    let actual = crate::native_artifacts::check(&ArtifactRequest {
        binding,
        request,
        expected,
        pseudo,
        sample: u32::try_from(sample).map_err(|error| error.to_string())?,
    })?;
    Ok((json!({"passed":true}), actual))
}

pub(crate) fn needs_oracle(executors: impl IntoIterator<Item = PropertyExecutor>) -> bool {
    executors.into_iter().any(supports)
}

fn requests(
    binding: &PropertyBinding,
    cases: &[Value],
    selection: (&Vocabulary, u32),
) -> Result<Vec<Value>, String> {
    let (vocabulary, first) = selection;
    let end = first
        .checked_add(binding.samples)
        .ok_or("Sample range overflow")?;
    let selected = selected_cases(binding, cases);
    if selected.is_empty() {
        return Err("No native property scenarios".to_owned());
    }
    if binding.executor == PropertyExecutor::NativeRoots {
        return root_requests(binding.seed, (vocabulary, first, end));
    }
    (first..end)
        .map(|sample| {
            let index = usize::try_from(
                binding
                    .seed
                    .wrapping_add(u64::from(sample).wrapping_mul(37)),
            )
            .map_err(|error| error.to_string())?
            .checked_rem(selected.len())
            .ok_or("No native cases")?;
            selected
                .get(index)
                .and_then(|fixture| fixture.get("request"))
                .cloned()
                .ok_or("Missing native request".to_owned())
        })
        .collect()
}

fn root_requests(seed: u64, window: (&Vocabulary, u32, u32)) -> Result<Vec<Value>, String> {
    let (vocabulary, first, end) = window;
    see_conformance::memory_fixtures::generate(seed, end, vocabulary)?
        .iter()
        .skip(usize::try_from(first).map_err(|error| error.to_string())?)
        .map(|fixture| {
            Ok(
                json!({"kind":"execute","program":fixture["program"],"profile":"es",
                "seed":seed,"inputs":[],"gc_stress":false}),
            )
        })
        .collect()
}

pub(crate) fn contract(response: &Value) -> Value {
    let errors: Vec<Value> = response.get("diagnostics").and_then(Value::as_array).into_iter().flatten()
        .filter(|diagnostic| diagnostic["severity"] == "error")
        .map(|diagnostic| json!({"code":diagnostic["code"],"arguments":diagnostic["arguments"],"span":diagnostic["span"]})).collect();
    json!({"output":response["output"],"termination":response["termination"],"errors":errors})
}

fn counterexample(
    binding: &PropertyBinding,
    request: &Value,
    sample: usize,
    values: (Value, Value),
) -> Result<Counterexample, String> {
    Ok(Counterexample {
        sample: u32::try_from(sample).map_err(|error| error.to_string())?,
        program: request["program"].as_str().unwrap_or("").to_owned(),
        profile: request["profile"].as_str().unwrap_or("").to_owned(),
        expected: values.0,
        actual: values.1,
        reproduction: vec![
            "see".to_owned(),
            "conform".to_owned(),
            "--subject".to_owned(),
            "aot".to_owned(),
            "--operation".to_owned(),
            "properties".to_owned(),
            "--property".to_owned(),
            binding.reference.clone(),
            "--seed".to_owned(),
            binding.seed.to_string(),
            "--samples".to_owned(),
            "1".to_owned(),
            "--sample".to_owned(),
            sample.to_string(),
            "--output".to_owned(),
            "results/native-reproduction.json".to_owned(),
        ],
    })
}

fn eligible(binding: &PropertyBinding, fixture: &Value) -> bool {
    let specification = fixture["specification"].as_str().unwrap_or("");
    let termination = fixture
        .pointer("/expected/terminacion")
        .and_then(Value::as_str);
    if crate::native_artifacts::supports(binding.executor) {
        return specification == "RT.PROCESS" && simulates_no_host(fixture);
    }
    if requests_external_cancellation(fixture) {
        return false;
    }
    if binding.executor == PropertyExecutor::NativeDiagnostics {
        return termination == Some("failed");
    }
    specification.starts_with("LANG.")
        || specification.starts_with("MEM.")
        || specification.starts_with("RT.")
}

fn requests_external_cancellation(fixture: &Value) -> bool {
    ["cancel_at_statement", "cancel_at_poll"]
        .iter()
        .any(|field| fixture.pointer(&format!("/request/{field}")).is_some())
}

pub(crate) fn simulates_no_host(fixture: &Value) -> bool {
    fixture.pointer("/request/host").is_none_or(Value::is_null)
}

pub(crate) fn pending_report(binding: &PropertyBinding) -> Result<PropertyRun, String> {
    let mut report = initial_report(binding)?;
    report.verdict = "pendiente".to_owned();
    Ok(report)
}

fn initial_report(binding: &PropertyBinding) -> Result<PropertyRun, String> {
    let (specification, property) = binding
        .reference
        .split_once('#')
        .ok_or("Invalid native property")?;
    Ok(PropertyRun {
        specification: specification.to_owned(),
        property: property.to_owned(),
        seed: binding.seed,
        samples: binding.samples,
        completed: 0,
        verdict: "cumple".to_owned(),
        counterexample: None,
    })
}

pub(crate) fn supports(executor: PropertyExecutor) -> bool {
    [
        PropertyExecutor::NativeEquivalence,
        PropertyExecutor::NativeRoots,
        PropertyExecutor::NativeDiagnostics,
    ]
    .contains(&executor)
        || crate::native_artifacts::supports(executor)
}

fn sample_number(arguments: &Arguments, offset: usize) -> Result<usize, String> {
    let first: u32 = crate::property_selection::number(arguments, "sample")?.unwrap_or(0);
    usize::try_from(first)
        .map_err(|error| error.to_string())?
        .checked_add(offset)
        .ok_or("Sample range overflow".to_owned())
}

fn selected_cases<'cases>(binding: &PropertyBinding, cases: &'cases [Value]) -> Vec<&'cases Value> {
    cases
        .iter()
        .filter(|fixture| eligible(binding, fixture))
        .filter(|fixture| fixture.pointer("/request/observe") != Some(&json!("events")))
        .collect()
}

fn native_request(binding: &PropertyBinding, request: &Value) -> Result<Value, String> {
    let mut actual = request.clone();
    if binding.executor == PropertyExecutor::NativeRoots {
        actual
            .as_object_mut()
            .ok_or("Invalid native request")?
            .insert("gc_stress".to_owned(), json!(true));
    }
    Ok(actual)
}
