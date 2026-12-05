use super::property_workers::{
    Shard, WorkUnit, collect, merge_shards, plan, same_subject_version, shard_limit, shards, whole,
};
use see_model::properties::{Counterexample, PropertyRun};
use serde_json::json;

fn report(samples: u32, completed: u32, failing: Option<u32>) -> PropertyRun {
    PropertyRun {
        specification: "MEM.IDENTITY@1.0.0".to_owned(),
        property: "P1".to_owned(),
        seed: 42,
        samples,
        completed,
        verdict: if failing.is_some() {
            "incumple"
        } else {
            "cumple"
        }
        .to_owned(),
        counterexample: failing.map(|sample| Counterexample {
            sample,
            profile: "es".to_owned(),
            program: String::new(),
            expected: json!(1),
            actual: json!(2),
            reproduction: Vec::new(),
        }),
    }
}

fn positions(queue: &[WorkUnit]) -> Vec<usize> {
    queue.iter().map(|unit| unit.position).collect()
}

#[test]
fn the_plan_balances_costs_and_keeps_registry_order_inside_each_queue() {
    let units = vec![whole(0, 10), whole(1, 40), whole(2, 30), whole(3, 20)];
    let queues = plan(units, 2);
    let order: Vec<Vec<usize>> = queues.iter().map(|queue| positions(queue)).collect();
    assert_eq!(order, vec![vec![0, 1], vec![2, 3]]);
}

#[test]
fn one_worker_runs_every_binding_in_registry_order() {
    let queues = plan(vec![whole(0, 1), whole(1, 90), whole(2, 5)], 1);
    let order: Vec<Vec<usize>> = queues.iter().map(|queue| positions(queue)).collect();
    assert_eq!(order, vec![vec![0, 1, 2]]);
}

#[test]
fn surplus_workers_and_single_bindings_open_no_idle_queue() {
    assert_eq!(plan(vec![whole(0, 5), whole(1, 5)], 8).len(), 2);
    assert_eq!(plan(vec![whole(0, 5)], 4).len(), 1);
    assert!(plan(Vec::new(), 4).is_empty());
}

#[test]
fn collection_restores_registry_order_and_merges_complete_shards() -> Result<(), String> {
    let split = shards(1, 10, 1, 4);
    assert_eq!(split.len(), 3);
    let mut results: Vec<(WorkUnit, PropertyRun)> = split
        .into_iter()
        .rev()
        .map(|unit| {
            let count = unit.shard.map_or(0, |shard| shard.count);
            (unit, report(count, count, None))
        })
        .collect();
    results.push((whole(2, 3), report(3, 3, None)));
    results.insert(0, (whole(0, 1), report(1, 1, None)));
    let collected = collect(results, 0)?;
    let order: Vec<usize> = collected.iter().map(|(position, _)| *position).collect();
    assert_eq!(order, vec![0, 1, 2]);
    let merged = collected
        .get(1)
        .map(|(_, run)| (run.samples, run.completed));
    assert_eq!(merged, Some((10, 10)));
    Ok(())
}

#[test]
fn a_binding_with_missing_shards_is_left_out_of_partial_evidence() -> Result<(), String> {
    let mut split = shards(0, 10, 1, 4);
    split.remove(1);
    let results = split
        .into_iter()
        .map(|unit| (unit, report(4, 4, None)))
        .collect();
    assert!(collect(results, 0)?.is_empty());
    Ok(())
}

#[test]
fn shards_are_contiguous_and_cover_the_planned_samples() {
    let units = shards(5, 1670, 2, 836);
    let covered: Vec<Shard> = units.iter().filter_map(|unit| unit.shard).collect();
    assert_eq!(covered.len(), units.len());
    assert_eq!(covered.first().map(|shard| shard.first), Some(0));
    assert!(
        covered
            .iter()
            .zip(covered.iter().skip(1))
            .all(|(left, right)| { left.first.checked_add(left.count) == Some(right.first) })
    );
    assert_eq!(covered.iter().map(|shard| shard.count).sum::<u32>(), 1670);
    assert!(units.iter().all(|unit| unit.cost <= 836));
}

#[test]
fn small_or_empty_bindings_stay_whole() {
    assert_eq!(shards(3, 10, 1, 100), vec![whole(3, 10)]);
    assert_eq!(shards(3, 0, 1, 1), vec![whole(3, 0)]);
    assert_eq!(shard_limit(1000, 1), u64::MAX);
    assert_eq!(shard_limit(1000, 4), 62);
    assert_eq!(shard_limit(0, 4), 1);
}

#[test]
fn all_passing_shards_add_up_to_the_planned_samples() -> Result<(), String> {
    let merged = merge_shards(
        vec![report(4, 4, None), report(4, 4, None), report(2, 2, None)],
        10,
        0,
    )?;
    assert_eq!(
        (merged.samples, merged.completed, merged.verdict.as_str()),
        (10, 10, "cumple")
    );
    Ok(())
}

#[test]
fn a_failure_in_a_middle_shard_reports_the_serial_completed_count() -> Result<(), String> {
    let merged = merge_shards(
        vec![
            report(4, 4, None),
            report(4, 1, Some(105)),
            report(2, 2, None),
        ],
        10,
        100,
    )?;
    assert_eq!(
        (merged.samples, merged.completed, merged.verdict.as_str()),
        (10, 5, "incumple")
    );
    assert_eq!(
        merged.counterexample.map(|example| example.sample),
        Some(105)
    );
    Ok(())
}

#[test]
fn the_lowest_failing_sample_wins_across_shards() -> Result<(), String> {
    let merged = merge_shards(
        vec![
            report(4, 4, None),
            report(4, 3, Some(7)),
            report(2, 0, Some(8)),
        ],
        10,
        0,
    )?;
    assert_eq!(merged.completed, 7);
    assert_eq!(merged.counterexample.map(|example| example.sample), Some(7));
    let single = merge_shards(vec![report(6, 6, None)], 6, 0)?;
    assert_eq!((single.samples, single.completed), (6, 6));
    assert!(merge_shards(Vec::new(), 0, 0).is_err());
    Ok(())
}

#[test]
fn every_worker_session_must_report_the_same_subject_version() {
    let first = json!({"subject_version":"0.1.0"});
    let other = json!({"subject_version":"0.2.0"});
    assert_eq!(
        same_subject_version([&first, &first]),
        Ok("0.1.0".to_owned())
    );
    assert!(same_subject_version([&first, &other]).is_err());
    assert!(same_subject_version([&json!({})]).is_err());
}
