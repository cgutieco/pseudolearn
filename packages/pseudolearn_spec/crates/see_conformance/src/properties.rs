use crate::property_scenarios::{self, Scenario};
use see_generators::program::GenerationSeed;
use see_model::{
    Corpus,
    contract::Vocabulary,
    properties::{PropertyBinding, PropertyExecutor, PropertyRun},
};
use serde_json::Value;

pub trait PropertySubject {
    fn declaration(&self) -> &Value;
    fn exchange(&mut self, request: &Value) -> Result<Value, String>;
}

impl PropertySubject for crate::protocol::Session {
    fn declaration(&self) -> &Value {
        &self.hello
    }
    fn exchange(&mut self, request: &Value) -> Result<Value, String> {
        self.request(request)
    }
}

pub struct PropertyContext<'corpus> {
    pub corpus: &'corpus Corpus,
    pub vocabulary: &'corpus Vocabulary,
    pub subject: &'corpus str,
    pub first_sample: u32,
    pub exhaustive: bool,
    pub sample_count: Option<u32>,
}

pub fn run(
    binding: &PropertyBinding,
    context: &PropertyContext<'_>,
    subject: &mut impl PropertySubject,
) -> Result<PropertyRun, String> {
    if !crate::property_comparison::available(binding.executor, subject.declaration()) {
        return crate::property_evidence::pending(binding);
    }
    let scenarios = scenarios_for(binding, context, subject.declaration())?;
    run_samples(binding, context, subject, &scenarios)
}

pub fn planned(
    binding: &PropertyBinding,
    context: &PropertyContext<'_>,
    declaration: &Value,
) -> Result<Option<u32>, String> {
    if !crate::property_comparison::available(binding.executor, declaration) {
        return Ok(None);
    }
    let scenarios = scenarios_for(binding, context, declaration)?;
    planned_samples(binding.samples, context.exhaustive, scenarios.len()).map(Some)
}

fn scenarios_for(
    binding: &PropertyBinding,
    context: &PropertyContext<'_>,
    declaration: &Value,
) -> Result<Vec<Scenario>, String> {
    let compilation = binding.executor == see_model::properties::PropertyExecutor::CliIrRoundtrip;
    let scenarios = if compilation {
        property_scenarios::compilations(context.corpus, context.vocabulary)?
    } else {
        property_scenarios::executions(context.corpus, context.vocabulary)?
    };
    Ok(scenarios
        .into_iter()
        .filter(|scenario| compilation || property_scenarios::runnable_by(scenario, declaration))
        .collect())
}

fn run_samples(
    binding: &PropertyBinding,
    context: &PropertyContext<'_>,
    subject: &mut impl PropertySubject,
    scenarios: &[Scenario],
) -> Result<PropertyRun, String> {
    let mut report = crate::property_evidence::pending(binding)?;
    report.samples = sample_total(binding.samples, context, scenarios.len())?;
    for offset in 0..report.samples {
        let sample = context
            .first_sample
            .checked_add(offset)
            .ok_or("SEE-PROPERTY: sample overflow")?;
        let scenario = scenario(binding, context, scenarios, sample)?;
        if let Some((expected, actual)) =
            crate::property_comparison::check(binding.executor, &scenario, subject).map_err(
                |error| format!("{error}; property {}; sample {sample}", binding.reference),
            )?
        {
            report.counterexample = Some(crate::property_evidence::counterexample(
                binding,
                context,
                (sample, &scenario),
                (expected, actual),
            ));
            report.verdict = "incumple".to_owned();
            return Ok(report);
        }
        report.completed = report
            .completed
            .checked_add(1)
            .ok_or("SEE-PROPERTY: count overflow")?;
    }
    report.verdict = "cumple".to_owned();
    Ok(report)
}

fn profile_of(sample: u32) -> &'static str {
    if sample & 1 == 0 { "es" } else { "en" }
}

fn sampled_scenario(binding: &PropertyBinding, sample: u32) -> Option<Result<Scenario, String>> {
    let profile = profile_of(sample);
    match binding.executor {
        PropertyExecutor::MathOracle => Some(crate::property_math::scenario(binding.seed, sample)),
        PropertyExecutor::JsonTextRoundtrip => Some(Ok(crate::property_json_roundtrip::scenario(
            binding.seed,
            sample,
            profile,
        ))),
        PropertyExecutor::TimeIsoRoundtrip => Some(Ok(crate::property_time_roundtrip::scenario(
            binding.seed,
            sample,
            profile,
        ))),
        PropertyExecutor::DecimalsRoundtrip => Some(Ok(
            crate::property_decimals_roundtrip::scenario(binding.seed, sample, profile),
        )),
        _ => None,
    }
}

fn scenario(
    binding: &PropertyBinding,
    context: &PropertyContext<'_>,
    scenarios: &[Scenario],
    sample: u32,
) -> Result<Scenario, String> {
    if let Some(sampled) = sampled_scenario(binding, sample) {
        return sampled;
    }
    let index = usize::try_from(sample).map_err(|error| error.to_string())?;
    if let Some(scenario) = scenarios.get(index) {
        return Ok(scenario.clone());
    }
    property_scenarios::generated(
        GenerationSeed {
            seed: binding.seed,
            sample,
        },
        profile_of(sample),
        context.vocabulary,
    )
}

pub(crate) fn sample_total(
    requested: u32,
    context: &PropertyContext<'_>,
    cases: usize,
) -> Result<u32, String> {
    match context.sample_count {
        Some(count) => Ok(count),
        None => planned_samples(requested, context.exhaustive, cases),
    }
}

fn planned_samples(requested: u32, exhaustive: bool, cases: usize) -> Result<u32, String> {
    let cases = if exhaustive {
        u32::try_from(cases).map_err(|error| error.to_string())?
    } else {
        0
    };
    requested
        .checked_add(cases)
        .ok_or("SEE-PROPERTY: count overflow".to_owned())
}
