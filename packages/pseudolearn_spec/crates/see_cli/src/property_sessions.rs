use crate::native_properties::{self, NativeOracle};
use crate::property_worker::{Shared, Worker, WorkerFailure, WorkerOutcome, run_worker};
use crate::property_workers::{self, WorkUnit};
use crate::subject_adapters::PreparedAdapter;
use crate::{arguments::Arguments, rule_status::RuleStatus};
use see_conformance::{
    properties::{self, PropertyContext},
    protocol::Session,
};
use see_model::properties::{PropertyBinding, PropertyRun};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub(crate) struct PropertyPlan<'run> {
    pub(crate) arguments: &'run Arguments,
    pub(crate) context: &'run PropertyContext<'run>,
    pub(crate) bindings: &'run [PropertyBinding],
    pub(crate) status: &'run RuleStatus,
}

pub(crate) struct PropertyOutcome {
    pub(crate) reports: Vec<PropertyRun>,
    pub(crate) subject_version: String,
    pub(crate) stderr: String,
    pub(crate) failure: Option<String>,
}

pub(crate) fn run(
    plan: &PropertyPlan<'_>,
    adapter: &PreparedAdapter,
    workers: usize,
) -> Result<PropertyOutcome, String> {
    let first = start_subject(adapter)?;
    let queues = property_workers::plan(work_units(plan, &first.hello, workers)?, workers);
    let mut sessions = vec![first];
    while sessions.len() < queues.len() {
        sessions.push(start_subject(adapter)?);
    }
    let subject_version =
        property_workers::same_subject_version(sessions.iter().map(|session| &session.hello))?;
    let crew = assemble(plan, queues, sessions)?;
    let shared = Shared {
        plan,
        compiler: adapter.artifact_compiler(),
        stop: AtomicBool::new(false),
        counterexamples: Mutex::new(BTreeMap::new()),
    };
    let outcomes = std::thread::scope(|scope| {
        let handles: Vec<_> = crew
            .into_iter()
            .map(|worker| scope.spawn(|| run_worker(&shared, worker)))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .map_err(|_| "SEE-PROPERTY: a property worker stopped unexpectedly".to_owned())
            })
            .collect::<Result<Vec<WorkerOutcome>, String>>()
    })?;
    combine(plan, outcomes, subject_version)
}

fn start_subject(adapter: &PreparedAdapter) -> Result<Session, String> {
    Session::start(&mut adapter.command(), Duration::from_secs(300))
}

fn is_native(plan: &PropertyPlan<'_>, binding: &PropertyBinding) -> bool {
    native_properties::supports(binding.executor)
        && !plan
            .status
            .property_is_pending(plan.context.corpus, &binding.reference)
}

fn work_units(
    plan: &PropertyPlan<'_>,
    declaration: &serde_json::Value,
    workers: usize,
) -> Result<Vec<WorkUnit>, String> {
    let mut sized = Vec::new();
    for (position, binding) in plan.bindings.iter().enumerate() {
        let shardable = workers > 1
            && !is_native(plan, binding)
            && !plan
                .status
                .property_is_pending(plan.context.corpus, &binding.reference);
        let planned = if shardable {
            properties::planned(binding, plan.context, declaration)?
        } else {
            None
        };
        sized.push((position, binding, planned));
    }
    let total = sized.iter().fold(0_u64, |total, (_, binding, planned)| {
        total.saturating_add(cost(binding, planned.unwrap_or(binding.samples)))
    });
    let limit = property_workers::shard_limit(total, workers);
    Ok(sized
        .into_iter()
        .flat_map(|(position, binding, planned)| match planned {
            Some(samples) => property_workers::shards(
                position,
                samples,
                property_workers::requests_per_sample(binding.executor),
                limit,
            ),
            None => vec![property_workers::whole(
                position,
                cost(binding, binding.samples),
            )],
        })
        .collect())
}

fn cost(binding: &PropertyBinding, samples: u32) -> u64 {
    u64::from(samples).saturating_mul(property_workers::requests_per_sample(binding.executor))
}

fn assemble(
    plan: &PropertyPlan<'_>,
    queues: Vec<Vec<WorkUnit>>,
    sessions: Vec<Session>,
) -> Result<Vec<Worker>, String> {
    let needs_oracle = |queue: &Vec<WorkUnit>| {
        native_properties::needs_oracle(
            queue
                .iter()
                .filter_map(|unit| plan.bindings.get(unit.position))
                .filter(|binding| is_native(plan, binding))
                .map(|binding| binding.executor),
        )
    };
    let engine = oracle_engine(plan, queues.iter().any(needs_oracle))?;
    let mut crew = Vec::new();
    for (queue, session) in queues.into_iter().zip(sessions) {
        let oracle = match &engine {
            Some(engine) if needs_oracle(&queue) => Some(NativeOracle::start(
                plan.arguments,
                plan.context.corpus,
                engine,
            )?),
            _ => None,
        };
        crew.push(Worker {
            queue,
            session,
            oracle,
        });
    }
    Ok(crew)
}

fn oracle_engine(
    plan: &PropertyPlan<'_>,
    needed: bool,
) -> Result<Option<crate::subject_adapters::PreparedAdapter>, String> {
    if !needed {
        return Ok(None);
    }
    let (engine, _) = crate::subject_adapters::subject_configuration(
        plan.arguments,
        plan.context.corpus,
        "engine",
    )?;
    Ok(Some(engine))
}

fn first_unexcused(
    failures: Vec<WorkerFailure>,
    runs: &[(WorkUnit, PropertyRun)],
    first_sample: u32,
) -> Option<String> {
    failures
        .into_iter()
        .find(|failure| !property_workers::excused(failure, runs, first_sample))
        .map(|failure| failure.message)
}

fn combine(
    plan: &PropertyPlan<'_>,
    outcomes: Vec<WorkerOutcome>,
    subject_version: String,
) -> Result<PropertyOutcome, String> {
    let mut runs = Vec::new();
    let mut stderr = String::new();
    let mut failures = Vec::new();
    for outcome in outcomes {
        runs.extend(outcome.runs);
        stderr.push_str(&outcome.stderr);
        failures.extend(outcome.failure);
    }
    let failure = first_unexcused(failures, &runs, plan.context.first_sample);
    let reports = property_workers::collect(runs, plan.context.first_sample)?
        .into_iter()
        .filter(|(position, report)| {
            let exempt = plan.bindings.get(*position).is_some_and(|binding| {
                plan.status
                    .property_is_exempt(plan.context.corpus, &binding.reference)
            });
            !(report.verdict == "pendiente" && exempt)
        })
        .map(|(_, report)| report)
        .collect();
    Ok(PropertyOutcome {
        reports,
        subject_version,
        stderr,
        failure,
    })
}
