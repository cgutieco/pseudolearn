use super::property_worker::{WorkerFailure, absolute_first, shard_context};
use super::property_workers::{Shard, WorkUnit, collect, excused, shards, whole};
use see_conformance::properties::PropertyContext;
use see_model::properties::{Counterexample, PropertyRun};
use serde_json::json;

fn base<'corpus>(
    corpus: &'corpus see_model::Corpus,
    vocabulary: &'corpus see_model::contract::Vocabulary,
    first_sample: u32,
) -> PropertyContext<'corpus> {
    PropertyContext {
        corpus,
        vocabulary,
        subject: "aot",
        first_sample,
        exhaustive: true,
        sample_count: None,
    }
}

fn shard(first: u32, count: u32) -> Shard {
    Shard {
        first,
        count,
        planned: 12,
    }
}

fn run(samples: u32, completed: u32, failing: Option<u32>) -> PropertyRun {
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

fn unit(first: u32) -> WorkUnit {
    WorkUnit {
        position: 0,
        shard: Some(shard(first, 4)),
        cost: 4,
    }
}

#[test]
fn a_shard_context_offsets_the_first_sample_and_fixes_the_count() -> Result<(), String> {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    let context = shard_context(&base(&corpus, &vocabulary, 10), Some(shard(4, 3)))?;
    assert_eq!((context.first_sample, context.sample_count), (14, Some(3)));
    assert!(context.exhaustive);
    Ok(())
}

#[test]
fn a_whole_binding_keeps_the_base_context() -> Result<(), String> {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    let context = shard_context(&base(&corpus, &vocabulary, 5), None)?;
    assert_eq!((context.first_sample, context.sample_count), (5, None));
    Ok(())
}

#[test]
fn a_shard_beyond_the_sample_range_is_an_error() {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    assert!(shard_context(&base(&corpus, &vocabulary, u32::MAX), Some(shard(1, 1))).is_err());
    assert_eq!(absolute_first(u32::MAX, shard(1, 1)), None);
}

#[test]
fn a_later_shard_failure_after_a_counterexample_is_excused() {
    let runs = vec![(unit(0), run(4, 4, None)), (unit(4), run(4, 1, Some(5)))];
    let failure = WorkerFailure {
        unit: Some(unit(8)),
        abandoned: Vec::new(),
        message: "SEE-PROTOCOL: subject request timeout".to_owned(),
    };
    assert!(excused(&failure, &runs, 0));
}

#[test]
fn other_failures_stay_fatal() {
    let runs = vec![(unit(0), run(4, 4, None))];
    let before_counterexample = WorkerFailure {
        unit: Some(unit(4)),
        abandoned: Vec::new(),
        message: String::new(),
    };
    assert!(!excused(&before_counterexample, &runs, 0));
    let whole_binding = WorkerFailure {
        unit: Some(whole(1, 3)),
        abandoned: Vec::new(),
        message: String::new(),
    };
    assert!(!excused(&whole_binding, &runs, 0));
    let closing = WorkerFailure {
        unit: None,
        abandoned: Vec::new(),
        message: String::new(),
    };
    assert!(!excused(&closing, &runs, 0));
    let failing = vec![(unit(0), run(4, 2, Some(2)))];
    let abandons_other_binding = WorkerFailure {
        unit: Some(unit(4)),
        abandoned: vec![whole(1, 3)],
        message: String::new(),
    };
    assert!(!excused(&abandons_other_binding, &failing, 0));
}

#[test]
fn a_counterexample_prefix_is_enough_to_merge_a_binding() -> Result<(), String> {
    let split = shards(0, 12, 1, 4);
    let mut parts = split.into_iter();
    let results: Vec<(WorkUnit, PropertyRun)> = [run(4, 4, None), run(4, 2, Some(6))]
        .into_iter()
        .filter_map(|report| parts.next().map(|unit| (unit, report)))
        .collect();
    let merged = collect(results, 0)?;
    let summary: Vec<(u32, u32, String)> = merged
        .into_iter()
        .map(|(_, report)| (report.samples, report.completed, report.verdict))
        .collect();
    assert_eq!(summary, vec![(12, 6, "incumple".to_owned())]);
    Ok(())
}
