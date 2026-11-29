use coding_core::{Codeword, Encoder, NoopObserver};
use gf2m::{Gf16, Gf4, Gf4096, Gf8};
use gf_linalg::{EnumerableField, Vector};
use gfpm::Gf9;
use hermite_codes::{HermiteConfigurator, HermiteError};

#[test]
fn configures_the_code_from_the_paper() {
    let code = HermiteConfigurator::new(51).build::<Gf16>().unwrap();
    assert_eq!(code.q(), 4);
    assert_eq!(code.m(), 51);
    assert_eq!(code.message_len(), 46);
    assert_eq!(code.message_bytes().get(), 23);
    assert_eq!(code.codeword_len(), 64);
    assert_eq!(code.designed_distance(), 13);
    assert_eq!(
        &code.message_basis()[..6],
        &[(0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (0, 2)]
    );
    assert_eq!(code.check_basis().len(), 18);
    assert!(code.check_basis().iter().all(|&(a, b)| 4 * a + 5 * b <= 23));
}

#[test]
fn encodes_coefficients_in_curve_point_order() {
    let mut code = HermiteConfigurator::new(3).build::<Gf4>().unwrap();
    let zero = Gf4::zero();
    let one = Gf4::one();
    let alpha = Gf4::alpha();
    assert_eq!(
        code.points(),
        &[
            (zero, zero),
            (zero, one),
            (one, alpha),
            (one, alpha + one),
            (alpha, alpha),
            (alpha, alpha + one),
            (alpha + one, alpha),
            (alpha + one, alpha + one),
        ]
    );

    let message = [one, alpha, one];
    let expected: Vec<_> = code
        .points()
        .iter()
        .map(|&(x, y)| one + alpha * x + y)
        .collect();
    let mut observer = |_: &()| panic!("кодер не отправляет события");
    assert_eq!(
        code.encode(message.as_slice(), &mut observer).unwrap(),
        Codeword(expected)
    );
    assert_eq!(
        code.encode(&message[..2], &mut NoopObserver),
        Err(HermiteError::MessageLengthMismatch {
            expected: 3,
            actual: 2,
        })
    );
}

fn check_encoded_syndrome<F: EnumerableField>(m: u32) {
    let mut code = HermiteConfigurator::new(m).build::<F>().unwrap();
    let checks = code.parity_check_matrix().unwrap();
    assert_eq!(checks.rank(), code.codeword_len() - code.message_len());
    let message: Vec<_> = (0..code.message_len())
        .map(|i| F::from_index((i as u128 % F::order()) as u64).unwrap())
        .collect();
    let Codeword(word) = code.encode(message.as_slice(), &mut NoopObserver).unwrap();
    let syndrome = checks.try_mul_vector(&Vector::new(word)).unwrap();
    assert!(syndrome.as_slice().iter().all(|&value| value.is_zero()));
}

#[test]
fn parity_checks_annihilate_codewords_in_both_field_families() {
    check_encoded_syndrome::<Gf16>(51);
    check_encoded_syndrome::<Gf9>(11);
}

#[test]
fn rejects_unsupported_fields_and_configurations() {
    assert_eq!(
        HermiteConfigurator::new(3).build::<Gf8>().unwrap_err(),
        HermiteError::UnsupportedFieldOrder { order: 8 }
    );
    assert_eq!(
        HermiteConfigurator::new(3).build::<Gf4096>().unwrap_err(),
        HermiteError::UnsupportedFieldOrder { order: 4096 }
    );

    for m in [0, 8, u32::MAX] {
        assert_eq!(
            HermiteConfigurator::new(m).build::<Gf4>().unwrap_err(),
            HermiteError::InvalidPoleOrder {
                m,
                min: 1,
                max_exclusive: 8,
            }
        );
    }
    assert_eq!(
        HermiteConfigurator::new(1)
            .build::<Gf4>()
            .unwrap()
            .message_len(),
        1
    );
    assert_eq!(
        HermiteConfigurator::new(7)
            .build::<Gf4>()
            .unwrap()
            .message_len(),
        7
    );
}
