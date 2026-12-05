use crate::property_selection::{number, selected};
use crate::property_sessions::{PropertyOutcome, PropertyPlan};
use crate::{arguments::Arguments, storage};
use see_conformance::properties::PropertyContext;
use see_model::{Corpus, contract::Vocabulary, evidence::Evidence, properties::PropertyRegistry};

const RESTRICTING_OPTIONS: &[&str] = &["only", "property", "sample", "samples", "seed"];

pub fn execute(arguments: &Arguments, corpus: &Corpus) -> Result<String, String> {
    refuse_restricted_overwrite(arguments)?;
    let workers = worker_count(arguments)?;
    let subject = arguments
        .options
        .get("subject")
        .ok_or("Missing --subject")?;
    let (adapter, _) = crate::subject_adapters::subject_configuration(arguments, corpus, subject)?;
    let registry: PropertyRegistry =
        storage::read_json(&arguments.root.join("property-conformance.json"))?;
    let vocabulary: Vocabulary =
        storage::read_json(&arguments.root.join("specifications/cases/vocabulary.json"))?;
    let context = PropertyContext {
        corpus,
        vocabulary: &vocabulary,
        subject,
        first_sample: number(arguments, "sample")?.unwrap_or(0),
        exhaustive: !arguments.options.contains_key("sample"),
        sample_count: None,
    };
    let bindings = selected(arguments, corpus, registry.entries)?;
    let status = crate::rule_status::RuleStatus::load(&arguments.root, subject)?;
    let plan = PropertyPlan {
        arguments,
        context: &context,
        bindings: &bindings,
        status: &status,
    };
    let outcome = crate::property_sessions::run(&plan, &adapter, workers)?;
    let (evidence, failure) = evidence_of(subject, corpus, outcome)?;
    match failure {
        Some(failure) => Err(crate::property_evidence_files::save_partial(
            arguments, evidence, &failure,
        )?),
        None => crate::property_evidence_files::save(arguments, &evidence),
    }
}

fn evidence_of(
    subject: &str,
    corpus: &Corpus,
    outcome: PropertyOutcome,
) -> Result<(Evidence, Option<String>), String> {
    let evidence = Evidence {
        protocol: "see-protocol/1".to_owned(),
        subject: subject.to_owned(),
        subject_version: outcome.subject_version,
        corpus_hashes: hashes(corpus)?,
        observations: Vec::new(),
        properties: outcome.reports,
        stderr: outcome.stderr,
    };
    Ok((evidence, outcome.failure))
}

fn refuse_restricted_overwrite(arguments: &Arguments) -> Result<(), String> {
    let restricted = RESTRICTING_OPTIONS
        .iter()
        .any(|option| arguments.options.contains_key(*option));
    if restricted && !arguments.options.contains_key("output") {
        return Err("SEE-PROPERTY: a restricted run needs --output".to_owned());
    }
    Ok(())
}

fn worker_count(arguments: &Arguments) -> Result<usize, String> {
    let workers: usize = number(arguments, "workers")?.unwrap_or(1);
    if workers == 0 {
        return Err("SEE-PROPERTY: --workers needs at least one worker".to_owned());
    }
    Ok(workers)
}

fn hashes(corpus: &Corpus) -> Result<std::collections::BTreeMap<String, String>, String> {
    corpus
        .iter()
        .map(|specification| {
            Ok((
                specification.metadata.id.clone(),
                see_change::hash(specification)?,
            ))
        })
        .collect()
}
