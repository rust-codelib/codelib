use gf2m::Gf16;
use gfpm::Gf9;
use hermite_codes::{BivariatePolynomial, PolynomialError};

#[test]
fn arithmetic_and_evaluation_in_odd_characteristic() {
    let one = Gf9::one();
    let zero = Gf9::zero();
    let x = BivariatePolynomial::try_from_terms([((1, 0), one)]).unwrap();
    let y = BivariatePolynomial::try_from_terms([((0, 1), one)]).unwrap();
    let sum = x.try_add(&y).unwrap();
    let difference = x.try_sub(&y).unwrap();
    let product = sum.try_mul(&difference).unwrap();

    assert_eq!(
        product.terms().collect::<Vec<_>>(),
        [((0, 2), -one), ((2, 0), one)]
    );
    assert_eq!(sum.evaluate(one, Gf9::new(2)), zero);
    assert_eq!(product.evaluate(zero, one), -one);
    assert_eq!(
        sum.scale(-one).terms().collect::<Vec<_>>(),
        [((0, 1), -one), ((1, 0), -one)]
    );
    assert!(sum.try_sub(&sum).unwrap().is_zero());
    assert!(sum.scale(zero).is_zero());
    assert_eq!(product.coefficient((1, 1)), zero);
}

#[test]
fn weighted_order_and_duplicate_terms_in_binary_characteristic() {
    let one = Gf16::one();
    let polynomial = BivariatePolynomial::try_from_terms([
        ((3, 0), one),
        ((1, 2), one),
        ((2, 0), one),
        ((1, 2), one),
        ((0, 3), one),
    ])
    .unwrap();

    assert_eq!(polynomial.terms().count(), 3);
    assert_eq!(polynomial.leading_term((4, 5)), Some(((0, 3), one)));
    assert_eq!(polynomial.leading_term((1, 1)), Some(((3, 0), one)));
}

#[test]
fn hermitian_reduction_combines_terms_before_truncating() {
    let one = Gf16::one();
    let binary = BivariatePolynomial::try_from_terms([((10, 0), one)]).unwrap();
    let reduced_binary = binary.reduce_hermitian(4, Some(4)).unwrap();
    assert_eq!(reduced_binary.terms().collect::<Vec<_>>(), [((0, 2), one)]);

    let one = Gf9::one();
    let odd = BivariatePolynomial::try_from_terms([((8, 0), one)]).unwrap();
    let reduced_odd = odd.reduce_hermitian(3, None).unwrap();
    assert_eq!(
        reduced_odd.terms().collect::<Vec<_>>(),
        [((0, 2), one), ((0, 4), -one), ((0, 6), one)]
    );
    assert_eq!(
        reduced_odd.evaluate(one, Gf9::new(2)),
        odd.evaluate(one, Gf9::new(2))
    );
    assert_eq!(reduced_odd.reduce_hermitian(3, None).unwrap(), reduced_odd);
}

#[test]
fn exponent_overflow_and_coefficient_limits_are_checked() {
    let one = Gf16::one();
    let x = BivariatePolynomial::try_from_terms([((1, 0), one)]).unwrap();
    let high_x = BivariatePolynomial::try_from_terms([((u32::MAX, 0), one)]).unwrap();
    let high_y = BivariatePolynomial::try_from_terms([((5, u32::MAX), one)]).unwrap();
    assert_eq!(x.try_mul(&high_x), Err(PolynomialError::ExponentOverflow));
    assert_eq!(
        high_y.reduce_hermitian(4, None),
        Err(PolynomialError::ExponentOverflow)
    );
    assert!(high_y
        .reduce_hermitian(4, Some(u32::MAX))
        .unwrap()
        .is_zero());
    assert_eq!(
        x.reduce_hermitian(1, None),
        Err(PolynomialError::InvalidCurveParameter)
    );

    let max_terms = gf_linalg::MAX_POLYNOMIAL_BYTES / std::mem::size_of::<Gf16>();
    assert_eq!(
        BivariatePolynomial::try_from_terms((0..=max_terms as u32).map(|a| ((a, 0), one))),
        Err(PolynomialError::CoefficientLimitExceeded)
    );
}
