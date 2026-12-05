use crate::property_worker::WorkerFailure;
use see_model::properties::{PropertyExecutor, PropertyRun};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shard {
    pub(crate) first: u32,
    pub(crate) count: u32,
    pub(crate) planned: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkUnit {
    pub(crate) position: usize,
    pub(crate) shard: Option<Shard>,
    pub(crate) cost: u64,
}

pub(crate) fn requests_per_sample(executor: PropertyExecutor) -> u64 {
    if matches!(
        executor,
        PropertyExecutor::IdentityStability | PropertyExecutor::GcTransparency
    ) {
        2
    } else {
        1
    }
}

pub(crate) fn whole(position: usize, cost: u64) -> WorkUnit {
    WorkUnit {
        position,
        shard: None,
        cost,
    }
}

pub(crate) fn shard_limit(total_cost: u64, workers: usize) -> u64 {
    let divisor = u64::try_from(workers).unwrap_or(u64::MAX).saturating_mul(4);
    if workers <= 1 {
        return u64::MAX;
    }
    total_cost.checked_div(divisor).unwrap_or(0).max(1)
}

pub(crate) fn shards(position: usize, planned: u32, sample_cost: u64, limit: u64) -> Vec<WorkUnit> {
    let cost = u64::from(planned).saturating_mul(sample_cost);
    let size =
        u32::try_from(limit.checked_div(sample_cost).unwrap_or(limit).max(1)).unwrap_or(u32::MAX);
    if planned <= size {
        return vec![whole(position, cost)];
    }
    let mut units = Vec::new();
    let mut first = 0_u32;
    while first < planned {
        let count = size.min(planned.saturating_sub(first));
        units.push(WorkUnit {
            position,
            shard: Some(Shard {
                first,
                count,
                planned,
            }),
            cost: u64::from(count).saturating_mul(sample_cost),
        });
        first = first.saturating_add(count);
    }
    units
}

pub(crate) fn plan(units: Vec<WorkUnit>, workers: usize) -> Vec<Vec<WorkUnit>> {
    let mut queues: Vec<(u64, Vec<WorkUnit>)> =
        (0..workers.max(1)).map(|_| (0, Vec::new())).collect();
    let mut ordered = units;
    ordered.sort_by(|left, right| {
        right
            .cost
            .cmp(&left.cost)
            .then(order_key(left).cmp(&order_key(right)))
    });
    for unit in ordered {
        if let Some(lightest) = queues.iter_mut().min_by_key(|(load, _)| *load) {
            lightest.0 = lightest.0.saturating_add(unit.cost);
            lightest.1.push(unit);
        }
    }
    queues
        .into_iter()
        .map(|(_, mut queue)| {
            queue.sort_by_key(order_key);
            queue
        })
        .filter(|queue| !queue.is_empty())
        .collect()
}

fn order_key(unit: &WorkUnit) -> (usize, u32) {
    (unit.position, unit.shard.map_or(0, |shard| shard.first))
}

pub(crate) fn collect(
    results: Vec<(WorkUnit, PropertyRun)>,
    first_sample: u32,
) -> Result<Vec<(usize, PropertyRun)>, String> {
    let mut complete = BTreeMap::new();
    let mut sharded: BTreeMap<usize, Vec<(Shard, PropertyRun)>> = BTreeMap::new();
    for (unit, run) in results {
        match unit.shard {
            None => {
                complete.insert(unit.position, run);
            }
            Some(shard) => sharded.entry(unit.position).or_default().push((shard, run)),
        }
    }
    for (position, mut parts) in sharded {
        parts.sort_by_key(|(shard, _)| shard.first);
        if let Some(planned) = covered(&parts) {
            let runs = parts.into_iter().map(|(_, run)| run).collect();
            complete.insert(position, merge_shards(runs, planned, first_sample)?);
        }
    }
    Ok(complete.into_iter().collect())
}

fn covered(parts: &[(Shard, PropertyRun)]) -> Option<u32> {
    let mut next = 0_u32;
    for (shard, run) in parts {
        if shard.first != next {
            return None;
        }
        if run.verdict == "incumple" {
            return Some(shard.planned);
        }
        next = next.checked_add(shard.count)?;
    }
    let planned = parts.first().map(|(shard, _)| shard.planned)?;
    (next == planned).then_some(planned)
}

pub(crate) fn merge_shards(
    shards: Vec<PropertyRun>,
    planned: u32,
    first: u32,
) -> Result<PropertyRun, String> {
    let failing = shards
        .iter()
        .filter(|run| run.verdict == "incumple")
        .min_by_key(|run| failing_sample(run));
    if let Some(run) = failing {
        let mut merged = run.clone();
        merged.samples = planned;
        merged.completed = failing_sample(run)
            .checked_sub(first)
            .ok_or("SEE-PROPERTY: counterexample before the first sample")?;
        return Ok(merged);
    }
    let mut merged = shards
        .first()
        .cloned()
        .ok_or("SEE-PROPERTY: no shards to merge")?;
    if shards.iter().any(|run| run.verdict != "cumple") {
        return Ok(merged);
    }
    merged.samples = planned;
    merged.completed = shards.iter().try_fold(0_u32, |total, run| {
        total
            .checked_add(run.completed)
            .ok_or("SEE-PROPERTY: count overflow")
    })?;
    Ok(merged)
}

fn failing_sample(run: &PropertyRun) -> u32 {
    run.counterexample
        .as_ref()
        .map_or(u32::MAX, |counterexample| counterexample.sample)
}

pub(crate) fn excused(
    failure: &WorkerFailure,
    runs: &[(WorkUnit, PropertyRun)],
    first_sample: u32,
) -> bool {
    let Some((position, shard)) = failure
        .unit
        .as_ref()
        .and_then(|unit| unit.shard.map(|shard| (unit.position, shard)))
    else {
        return false;
    };
    let earlier_counterexample = runs
        .iter()
        .filter(|(unit, _)| unit.position == position)
        .filter_map(|(_, run)| run.counterexample.as_ref())
        .any(|example| Some(example.sample) < first_sample.checked_add(shard.first));
    let only_later_shards = failure.abandoned.iter().all(|unit| {
        unit.position == position && unit.shard.is_some_and(|later| later.first > shard.first)
    });
    earlier_counterexample && only_later_shards
}

pub(crate) fn same_subject_version<'hello>(
    hellos: impl IntoIterator<Item = &'hello Value>,
) -> Result<String, String> {
    let versions: Vec<&str> = hellos
        .into_iter()
        .map(|hello| {
            hello
                .get("subject_version")
                .and_then(Value::as_str)
                .unwrap_or("")
        })
        .collect();
    let first = versions
        .first()
        .copied()
        .filter(|version| !version.is_empty())
        .ok_or("Missing subject version")?;
    if versions.iter().any(|version| *version != first) {
        return Err(format!(
            "SEE-PROPERTY: worker sessions report different subject versions: {}",
            versions.join(", ")
        ));
    }
    Ok(first.to_owned())
}
