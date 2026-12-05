use crate::native_properties::{self, NativeContext, NativeOracle};
use crate::property_sessions::PropertyPlan;
use crate::property_workers::{Shard, WorkUnit};
use see_conformance::{
    properties::{self, PropertyContext},
    protocol::Session,
};
use see_model::properties::PropertyRun;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct Worker {
    pub(crate) queue: Vec<WorkUnit>,
    pub(crate) session: Session,
    pub(crate) oracle: Option<NativeOracle>,
}

pub(crate) struct WorkerOutcome {
    pub(crate) runs: Vec<(WorkUnit, PropertyRun)>,
    pub(crate) stderr: String,
    pub(crate) failure: Option<WorkerFailure>,
}

pub(crate) struct WorkerFailure {
    pub(crate) unit: Option<WorkUnit>,
    pub(crate) abandoned: Vec<WorkUnit>,
    pub(crate) message: String,
}

pub(crate) struct Shared<'run> {
    pub(crate) plan: &'run PropertyPlan<'run>,
    pub(crate) compiler: Option<&'run Path>,
    pub(crate) stop: AtomicBool,
    pub(crate) counterexamples: Mutex<BTreeMap<usize, u32>>,
}

pub(crate) fn run_worker(shared: &Shared<'_>, mut worker: Worker) -> WorkerOutcome {
    let mut runs = Vec::new();
    let mut failure = None;
    let mut queue = std::mem::take(&mut worker.queue).into_iter();
    while let Some(unit) = queue.next() {
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        if superseded(shared, &unit) {
            continue;
        }
        match run_unit(shared, &unit, &mut worker) {
            Ok(run) => {
                record(shared, &unit, &run);
                runs.push((unit, run));
            }
            Err(message) => {
                if unit.shard.is_none() {
                    shared.stop.store(true, Ordering::Relaxed);
                }
                failure = Some(WorkerFailure {
                    unit: Some(unit),
                    abandoned: queue.collect(),
                    message,
                });
                break;
            }
        }
    }
    let (stderr, failure) = close(worker, failure);
    WorkerOutcome {
        runs,
        stderr,
        failure,
    }
}

pub(crate) fn absolute_first(base: u32, shard: Shard) -> Option<u32> {
    base.checked_add(shard.first)
}

fn superseded(shared: &Shared<'_>, unit: &WorkUnit) -> bool {
    let Some(shard) = unit.shard else {
        return false;
    };
    let first = absolute_first(shared.plan.context.first_sample, shard);
    shared.counterexamples.lock().ok().is_some_and(|found| {
        found
            .get(&unit.position)
            .is_some_and(|sample| Some(*sample) < first)
    })
}

fn record(shared: &Shared<'_>, unit: &WorkUnit, run: &PropertyRun) {
    let failing = run.counterexample.as_ref().map(|example| example.sample);
    if let (Some(_), Some(sample), Ok(mut found)) =
        (unit.shard, failing, shared.counterexamples.lock())
    {
        let lowest = found.entry(unit.position).or_insert(sample);
        *lowest = (*lowest).min(sample);
    }
}

fn run_unit(
    shared: &Shared<'_>,
    unit: &WorkUnit,
    worker: &mut Worker,
) -> Result<PropertyRun, String> {
    let plan = shared.plan;
    let binding = plan
        .bindings
        .get(unit.position)
        .ok_or("SEE-PROPERTY: unknown property work unit")?;
    if plan
        .status
        .property_is_pending(plan.context.corpus, &binding.reference)
    {
        return native_properties::pending_report(binding);
    }
    if native_properties::supports(binding.executor) {
        let oracle = worker
            .oracle
            .as_mut()
            .ok_or("SEE-PROPERTY: native property without an engine oracle")?;
        let mut native = NativeContext {
            arguments: plan.arguments,
            subject: &mut worker.session,
            oracle,
            compiler: shared.compiler,
        };
        return native_properties::run(binding, &mut native);
    }
    let context = shard_context(plan.context, unit.shard)?;
    properties::run(binding, &context, &mut worker.session)
}

pub(crate) fn shard_context<'run>(
    base: &PropertyContext<'run>,
    shard: Option<Shard>,
) -> Result<PropertyContext<'run>, String> {
    let (offset, sample_count) = shard.map_or((0, None), |shard| (shard.first, Some(shard.count)));
    Ok(PropertyContext {
        corpus: base.corpus,
        vocabulary: base.vocabulary,
        subject: base.subject,
        first_sample: base
            .first_sample
            .checked_add(offset)
            .ok_or("SEE-PROPERTY: sample overflow")?,
        exhaustive: base.exhaustive,
        sample_count: sample_count.or(base.sample_count),
    })
}

fn close(mut worker: Worker, failure: Option<WorkerFailure>) -> (String, Option<WorkerFailure>) {
    if failure.is_some() {
        return (String::new(), failure);
    }
    let mut closing = Vec::new();
    let stderr = worker.session.finish().unwrap_or_else(|error| {
        closing.push(error);
        String::new()
    });
    if let Some(Err(error)) = worker.oracle.take().map(NativeOracle::finish) {
        closing.push(error);
    }
    let failure = closing.into_iter().next().map(|message| WorkerFailure {
        unit: None,
        abandoned: Vec::new(),
        message,
    });
    (stderr, failure)
}
