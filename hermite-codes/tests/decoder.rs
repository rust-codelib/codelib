use coding_core::{Candidate, Codeword, DecodeOutcome, Decoder, Encoder, Message, NoopObserver};
use gf2m::{Gf16, Gf4};
use gf_linalg::EnumerableField;
use gfpm::Gf9;
use hermite_codes::{
    DecodeEvent, DecodeStopReason, HermiteCode, HermiteConfigurator, HermiteError,
};

fn check_correction<F: EnumerableField>(
    code: &mut HermiteCode<F>,
    message: &[F],
    word: &Codeword<Vec<F>>,
    errors: &[(usize, F)],
) {
    let mut received = word.0.clone();
    let mut expected_positions: Vec<_> = errors.iter().map(|&(position, _)| position).collect();
    expected_positions.sort_unstable();
    for &(position, magnitude) in errors {
        received[position] = received[position] + magnitude;
    }

    let mut events = Vec::new();
    let DecodeOutcome::Candidate(Candidate { value, checks }) = code
        .decode(received.as_slice(), &mut |event: &DecodeEvent| {
            events.push(*event)
        })
        .unwrap()
    else {
        panic!("ожидался исправленный блок");
    };
    assert_eq!(value.message, Message(message.to_vec()));
    assert_eq!(&value.word, word);
    assert_eq!(value.corrected_positions, expected_positions);
    assert_eq!(value.corrected_symbols(), errors.len());
    assert_eq!(checks.syndrome, vec![F::zero(); code.check_basis().len()]);
    assert!(matches!(events.as_slice(), [
        DecodeEvent::Started { radius, .. },
        DecodeEvent::Finished { corrected_symbols: Some(corrected) },
    ] if *radius == code.correction_radius() && *corrected == errors.len()));
}

#[test]
fn decodes_both_six_error_examples_from_the_paper() {
    let mut code = HermiteConfigurator::new(51).build::<Gf16>().unwrap();
    let message: Vec<_> = (0..code.message_len())
        .map(|index| Gf16::alpha().pow(index as u32))
        .collect();
    let word = code.encode(message.as_slice(), &mut NoopObserver).unwrap();
    let alpha = |exponent| Gf16::alpha().pow(exponent);
    let one = Gf16::one();
    let patterns = [
        [
            (one, alpha(1)),
            (one, alpha(2)),
            (alpha(8), alpha(14)),
            (one, alpha(8)),
            (alpha(1), alpha(6)),
            (Gf16::zero(), Gf16::zero()),
        ],
        [
            (one, alpha(1)),
            (one, alpha(2)),
            (one, alpha(4)),
            (one, alpha(8)),
            (alpha(1), alpha(6)),
            (alpha(2), alpha(3)),
        ],
    ];
    for pattern in patterns {
        let errors: Vec<_> = pattern
            .iter()
            .map(|point| (code.points().iter().position(|p| p == point).unwrap(), one))
            .collect();
        check_correction(&mut code, &message, &word, &errors);
    }
}

#[test]
fn decodes_clean_and_corrupted_words_in_odd_characteristic() {
    let mut code = HermiteConfigurator::new(17).build::<Gf9>().unwrap();
    let message: Vec<_> = (0..code.message_len())
        .map(|index| Gf9::new((index as u64 % 8) + 1))
        .collect();
    let word = code.encode(message.as_slice(), &mut NoopObserver).unwrap();
    let errors =
        [(0, 2), (2, 4), (7, 6), (18, 8)].map(|(position, value)| (position, Gf9::new(value)));
    check_correction(&mut code, &message, &word, &errors);
    check_correction(&mut code, &message, &word, &[]);
}

#[test]
fn decodes_every_two_error_pattern_for_a_small_code() {
    let mut code = HermiteConfigurator::new(2).build::<Gf4>().unwrap();
    let message = [Gf4::one(), Gf4::alpha()];
    let word = code.encode(message.as_slice(), &mut NoopObserver).unwrap();
    assert_eq!(code.correction_radius(), 2);
    for left in 0..code.codeword_len() {
        for right in left + 1..code.codeword_len() {
            for first in 1..4 {
                for second in 1..4 {
                    check_correction(
                        &mut code,
                        &message,
                        &word,
                        &[(left, Gf4::new(first)), (right, Gf4::new(second))],
                    );
                }
            }
        }
    }
}

#[test]
fn decodes_when_the_locator_order_is_above_the_designed_distance() {
    let mut code = HermiteConfigurator::new(61).build::<Gf16>().unwrap();
    let message = vec![Gf16::alpha(); code.message_len()];
    let word = code.encode(message.as_slice(), &mut NoopObserver).unwrap();
    assert_eq!(code.designed_distance(), 3);
    assert_eq!(code.correction_radius(), 1);
    // Первый неконстантный моном x имеет полюсный порядок 4.
    check_correction(&mut code, &message, &word, &[(37, Gf16::alpha())]);
}

#[test]
fn stops_without_a_candidate_and_rejects_wrong_length() {
    let mut code = HermiteConfigurator::new(1).build::<Gf4>().unwrap();
    let mut word = vec![Gf4::zero(); code.codeword_len()];
    word[..4].fill(Gf4::one());
    let mut events = Vec::new();
    let outcome = code
        .decode(word.as_slice(), &mut |event: &DecodeEvent| {
            events.push(*event)
        })
        .unwrap();
    assert_eq!(
        outcome,
        DecodeOutcome::Stopped(DecodeStopReason::NoCorrectionWithinRadius)
    );
    assert!(matches!(
        events.as_slice(),
        [
            DecodeEvent::Started { radius: 3, .. },
            DecodeEvent::Finished {
                corrected_symbols: None
            }
        ]
    ));
    assert_eq!(
        code.decode(&word[..7], &mut |_: &DecodeEvent| panic!("ошибка входа")),
        Err(HermiteError::WordLengthMismatch {
            expected: 8,
            actual: 7
        })
    );
}
