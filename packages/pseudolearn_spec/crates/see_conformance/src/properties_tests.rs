use crate::properties::{PropertyContext, sample_total};

fn context<'corpus>(
    corpus: &'corpus see_model::Corpus,
    vocabulary: &'corpus see_model::contract::Vocabulary,
    exhaustive: bool,
    sample_count: Option<u32>,
) -> PropertyContext<'corpus> {
    PropertyContext {
        corpus,
        vocabulary,
        subject: "engine",
        first_sample: 0,
        exhaustive,
        sample_count,
    }
}

#[test]
fn an_explicit_shard_count_replaces_the_planned_samples() -> Result<(), String> {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    assert_eq!(
        sample_total(100, &context(&corpus, &vocabulary, true, Some(7)), 40)?,
        7
    );
    assert_eq!(
        sample_total(100, &context(&corpus, &vocabulary, false, Some(7)), 40)?,
        7
    );
    Ok(())
}

#[test]
fn without_a_shard_count_the_exhaustive_mode_adds_every_case() -> Result<(), String> {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    assert_eq!(
        sample_total(100, &context(&corpus, &vocabulary, true, None), 40)?,
        140
    );
    assert_eq!(
        sample_total(100, &context(&corpus, &vocabulary, false, None), 40)?,
        100
    );
    Ok(())
}

#[test]
fn a_zero_shard_count_and_an_overflowing_plan_are_explicit() {
    let (corpus, vocabulary) = (Vec::new(), Default::default());
    assert_eq!(
        sample_total(100, &context(&corpus, &vocabulary, true, Some(0)), 40),
        Ok(0)
    );
    assert!(sample_total(u32::MAX, &context(&corpus, &vocabulary, true, None), 1).is_err());
}
